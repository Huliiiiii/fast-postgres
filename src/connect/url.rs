use std::borrow::Cow;
use std::net::Ipv6Addr;
use std::num::NonZeroU16;
use std::time::Duration;

use iri_string::types::UriAbsoluteStr;
use percent_encoding::percent_decode_str;

use super::runtime::{ChannelBinding, Tls};
use super::{Config, ConnectError, Endpoint, StartupConfig};

impl Config {
    /// Parses a `postgres://` or `postgresql://` URL.
    ///
    /// The URL must specify a user name and a single TCP host.
    ///
    /// # Supported query parameters
    ///
    /// - `application_name` sets the name the client sends to PostgreSQL at startup.
    /// - `connect_timeout` accepts an integer number of seconds.
    ///   Zero or negative values disable the timeout.
    /// - `sslmode` accepts `disable`, `require`, or `verify-full` (the default).
    ///   `require` is an alias for `verify-full`.
    /// - `sslrootcert` accepts a path to a PEM file.
    ///   The parser reads the file and replaces the built-in roots with its certificates.
    /// - `channel_binding` accepts `disable`, `require`, or `prefer` (the default).
    ///
    /// # Errors
    ///
    /// Returns an error if:
    ///
    /// - The URL is invalid or contains unsupported or repeated options.
    /// - `sslmode=disable` is combined with `sslrootcert` or `channel_binding=require`.
    /// - `sslrootcert` is `system` or specifies an unreadable or invalid file.
    /// - The build lacks the `tls` feature and the URL omits `sslmode=disable`.
    pub fn from_url(url: &str) -> Result<Self, ConnectError> {
        let url =
            UriAbsoluteStr::new(url).map_err(|_| ConnectError::new("invalid PostgreSQL URL"))?;
        if !matches!(url.scheme_str(), "postgres" | "postgresql") {
            return Err(ConnectError::new("expected a postgres or postgresql URL"));
        }

        let authority = url
            .authority_components()
            .ok_or_else(|| ConnectError::new("missing PostgreSQL URL authority"))?;
        let credentials = authority
            .userinfo()
            .ok_or_else(|| ConnectError::new("missing PostgreSQL user"))?;

        let (user, password) = match credentials.split_once(':') {
            Some((user, password)) => (user, Some(decode(password)?.into_owned())),
            None => (credentials, None),
        };

        if user.is_empty() {
            return Err(ConnectError::new("missing PostgreSQL user"));
        }

        let user = decode(user)?.into_owned();
        let database = match url.path_str().strip_prefix('/') {
            None | Some("") => user.clone(),
            Some(name) => {
                if name.contains('/') {
                    return Err(ConnectError::new("expected a single database name"));
                }
                decode(name)?.into_owned()
            }
        };

        let host = parse_host(authority.host())?;
        let port = match authority.port() {
            Some(port) => port
                .parse::<NonZeroU16>()
                .map_err(ConnectError::context("invalid PostgreSQL port"))?
                .get(),
            None => 5432,
        };

        let options = UrlOptions::parse(url.query_str().unwrap_or_default())?;
        let connect_timeout = options.connect_timeout()?;
        let tls = options.tls(&host)?;
        Ok(Self {
            endpoint: Endpoint::Tcp { host, port, tls },
            connect_timeout,
            startup: StartupConfig {
                user,
                database,
                password,
                application_name: options.application_name.map(Cow::into_owned),
            },
        })
    }
}

fn decode(component: &str) -> Result<Cow<'_, str>, ConnectError> {
    let decoded = percent_decode_str(component)
        .decode_utf8()
        .map_err(ConnectError::context("invalid UTF-8 in PostgreSQL URL"))?;
    if decoded.contains('\0') {
        return Err(ConnectError::new("NUL byte in PostgreSQL URL"));
    }
    Ok(decoded)
}

fn parse_host(host: &str) -> Result<String, ConnectError> {
    if let Some(ip) = host.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        return ip
            .parse::<Ipv6Addr>()
            .map(|ip| ip.to_string())
            .map_err(ConnectError::context("invalid IPv6 address"));
    }
    if host.is_empty()
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))
    {
        return Err(ConnectError::new("expected a single TCP host"));
    }
    Ok(host.to_owned())
}

#[derive(Default)]
struct UrlOptions<'a> {
    application_name: Option<Cow<'a, str>>,
    connect_timeout: Option<Cow<'a, str>>,
    sslmode: Option<Cow<'a, str>>,
    root_cert: Option<Cow<'a, str>>,
    channel_binding: Option<Cow<'a, str>>,
}

impl<'a> UrlOptions<'a> {
    fn parse(query: &'a str) -> Result<Self, ConnectError> {
        let mut options = Self::default();
        for pair in query.split_terminator('&') {
            let (key, value) = pair.split_once('=').ok_or_else(|| {
                ConnectError::new("expected a PostgreSQL URL option in the form name=value")
            })?;
            let key = decode(key)?;
            let option = match key.as_ref() {
                "application_name" => &mut options.application_name,
                "connect_timeout" => &mut options.connect_timeout,
                "sslmode" => &mut options.sslmode,
                "sslrootcert" => &mut options.root_cert,
                "channel_binding" => &mut options.channel_binding,
                _ => {
                    return Err(ConnectError::new(format!(
                        "unsupported PostgreSQL URL option {key:?}"
                    )));
                }
            };
            if option.is_some() {
                return Err(ConnectError::new(format!(
                    "duplicate PostgreSQL URL option {key:?}"
                )));
            }
            *option = Some(decode(value)?);
        }
        Ok(options)
    }

    fn connect_timeout(&self) -> Result<Option<Duration>, ConnectError> {
        let Some(value) = &self.connect_timeout else {
            return Ok(None);
        };
        let seconds = value
            .trim_matches(|c: char| c.is_ascii() && c.is_whitespace())
            .parse::<i32>()
            .map_err(ConnectError::context(
                "connect_timeout must be an integer in seconds",
            ))?;
        Ok(u64::try_from(seconds)
            .ok()
            .filter(|&seconds| seconds > 0)
            .map(Duration::from_secs))
    }

    fn tls(&self, host: &str) -> Result<Option<Tls>, ConnectError> {
        if self.root_cert.as_deref() == Some("system") {
            return Err(ConnectError::new("sslrootcert=system is unsupported"));
        }
        let channel_binding = match self.channel_binding.as_deref().unwrap_or("prefer") {
            "disable" => ChannelBinding::Disable,
            "prefer" => ChannelBinding::Prefer,
            "require" => ChannelBinding::Require,
            _ => {
                return Err(ConnectError::new(
                    "channel_binding must be disable, prefer, or require",
                ));
            }
        };
        match self.sslmode.as_deref().unwrap_or("verify-full") {
            "disable" => {
                if self.root_cert.is_some() {
                    return Err(ConnectError::new(
                        "sslrootcert conflicts with sslmode=disable",
                    ));
                }
                if channel_binding == ChannelBinding::Require {
                    return Err(ConnectError::new(
                        "channel_binding=require conflicts with sslmode=disable",
                    ));
                }
                Ok(None)
            }
            "verify-full" | "require" => {
                #[cfg(feature = "tls")]
                {
                    Tls::from_options(host, self.root_cert.as_deref(), channel_binding).map(Some)
                }
                #[cfg(not(feature = "tls"))]
                {
                    let _ = host;
                    Err(ConnectError::new(
                        "enable the tls feature to connect with TLS",
                    ))
                }
            }
            _ => Err(ConnectError::new(
                "sslmode must be disable, require, or verify-full",
            )),
        }
    }
}
