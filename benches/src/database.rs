use std::env;
use std::error::Error;
#[cfg(feature = "diesel-sync")]
use std::fmt::Write as _;
use std::time::Instant;

use tokio::net::TcpStream;
#[cfg(unix)]
use tokio::net::UnixStream;
use tokio_postgres::config::{Host, SslMode};
use tokio_util::compat::TokioAsyncReadCompatExt;

pub type BenchResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

fn parse_socket_path(path: &str) -> BenchResult<(&str, u16)> {
    if !path.starts_with('/') {
        return Err("FAST_POSTGRES_BENCH_SOCKET must be an absolute socket path".into());
    }
    let (directory, filename) = path
        .rsplit_once('/')
        .expect("an absolute Unix path starts with a slash");
    let port_text = filename.strip_prefix(".s.PGSQL.").unwrap_or_default();
    let port = port_text
        .parse::<u16>()
        .ok()
        .filter(|port| *port != 0 && port.to_string() == port_text)
        .ok_or(
            "the benchmark socket filename must be .s.PGSQL.<port> with a port from 1 to 65535",
        )?;
    let directory = if directory.is_empty() { "/" } else { directory };
    Ok((directory, port))
}

#[derive(Clone)]
pub struct Database {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub name: String,
    pub password: Option<String>,
    pub socket_directory: Option<String>,
    socket_path: Option<String>,
}

impl Database {
    pub fn from_env() -> BenchResult<Self> {
        let socket_path = match env::var("FAST_POSTGRES_BENCH_SOCKET") {
            Ok(_) if !cfg!(unix) => {
                return Err("FAST_POSTGRES_BENCH_SOCKET requires a Unix platform".into());
            }
            Ok(path) => Some(path),
            Err(env::VarError::NotPresent) => None,
            Err(env::VarError::NotUnicode(_)) => {
                return Err("FAST_POSTGRES_BENCH_SOCKET must be UTF-8".into());
            }
        };
        let socket = socket_path.as_deref().map(parse_socket_path).transpose()?;
        let url = match env::var("FAST_POSTGRES_BENCH_URL") {
            Ok(url) => url,
            Err(env::VarError::NotPresent) if socket.is_some() => {
                String::from("postgresql:///postgres")
            }
            Err(env::VarError::NotPresent) => {
                String::from("postgresql://postgres@127.0.0.1:5432/postgres")
            }
            Err(env::VarError::NotUnicode(_)) => {
                return Err("the benchmark URL must be UTF-8".into());
            }
        };
        if !url.starts_with("postgresql://") && !url.starts_with("postgres://") {
            return Err("the benchmark URL must start with postgresql:// or postgres://".into());
        }
        if url.contains(['?', '#']) {
            return Err("the benchmark URL does not support a query string or fragment".into());
        }
        let config: tokio_postgres::Config = url
            .parse()
            .map_err(|_| "invalid PostgreSQL benchmark URL")?;

        let (host, port, socket_directory) = if let Some((directory, port)) = socket {
            if !config.get_hosts().is_empty() || !config.get_ports().is_empty() {
                return Err(
                    "the benchmark URL must omit the host and port when a socket path is set"
                        .into(),
                );
            }
            (String::new(), port, Some(directory.to_owned()))
        } else {
            let [Host::Tcp(host)] = config.get_hosts() else {
                return Err("the benchmark URL requires exactly one TCP host".into());
            };
            if host.is_empty() || host.contains([',', '/']) {
                return Err("the benchmark URL requires exactly one TCP host".into());
            }
            let port = config.get_ports().first().copied().unwrap_or(5432);
            (host.clone(), port, None)
        };
        let user = config
            .get_user()
            .filter(|user| !user.is_empty())
            .unwrap_or("postgres");
        let name = config.get_dbname().unwrap_or("postgres");
        let password = config
            .get_password()
            .map(std::str::from_utf8)
            .transpose()
            .map_err(|_| "the benchmark URL password must be UTF-8")?;
        if [host.as_str(), user, name, password.unwrap_or_default()]
            .iter()
            .any(|value| value.contains('\0'))
        {
            return Err("the benchmark URL must not contain a NUL character".into());
        }

        Ok(Self {
            host,
            port,
            user: user.to_owned(),
            name: name.to_owned(),
            password: password.map(str::to_owned),
            socket_directory,
            socket_path,
        })
    }

    pub fn socket_path(&self) -> Option<&str> {
        self.socket_path.as_deref()
    }

    #[cfg(feature = "diesel-sync")]
    pub fn libpq_conninfo(&self) -> BenchResult<String> {
        let host = self.socket_directory.as_deref().unwrap_or(&self.host);
        let port = self.port.to_string();
        let options = [
            ("host", host),
            ("port", &port),
            ("user", &self.user),
            ("dbname", &self.name),
            ("sslmode", "disable"),
            ("gssencmode", "disable"),
        ];
        let mut conninfo = String::new();
        for (key, value) in options.into_iter().chain(
            self.password
                .as_deref()
                .map(|password| ("password", password)),
        ) {
            let value = value.replace('\\', "\\\\").replace('\'', "\\'");
            write!(conninfo, "{key}='{value}' ")?;
        }
        Ok(conninfo)
    }

    #[cfg(feature = "diesel-sync")]
    pub fn connect_diesel(&self) -> BenchResult<diesel::pg::PgConnection> {
        use diesel::Connection;

        Ok(diesel::pg::PgConnection::establish(
            &self.libpq_conninfo()?,
        )?)
    }

    pub async fn connect_fast(&self) -> BenchResult<fast_postgres::Client> {
        let config = fast_postgres::StartupConfig {
            user: self.user.clone(),
            database: self.name.clone(),
            password: self.password.clone(),
        };
        let sleep_until = |deadline: Instant| tokio::time::sleep_until(deadline.into());

        #[cfg(unix)]
        if let Some(path) = self.socket_path() {
            let socket = UnixStream::connect(path).await?;
            let (client, driver) = config.connect_on(socket.compat(), sleep_until).await?;
            tokio::spawn(driver);
            return Ok(client);
        }

        let socket = TcpStream::connect((self.host.as_str(), self.port)).await?;
        socket.set_nodelay(true)?;
        let (client, driver) = config.connect_on(socket.compat(), sleep_until).await?;
        tokio::spawn(driver);
        Ok(client)
    }

    fn tokio_config(&self) -> tokio_postgres::Config {
        let mut config = tokio_postgres::Config::new();
        if let Some(directory) = &self.socket_directory {
            config.host(directory);
        } else {
            config.host(&self.host);
        }
        config
            .port(self.port)
            .user(&self.user)
            .dbname(&self.name)
            .ssl_mode(SslMode::Disable);
        if let Some(password) = &self.password {
            config.password(password);
        }
        config
    }

    #[cfg(feature = "diesel-sync")]
    pub fn connect_postgres(&self) -> BenchResult<postgres::Client> {
        Ok(postgres::Config::from(self.tokio_config()).connect(postgres::NoTls)?)
    }

    pub async fn connect_tokio(&self) -> BenchResult<tokio_postgres::Client> {
        let (client, driver) = self.tokio_config().connect(tokio_postgres::NoTls).await?;
        tokio::spawn(async move { driver.await.expect("tokio-postgres connection failed") });
        Ok(client)
    }

    pub fn zero_options(&self) -> zero_postgres::Opts {
        zero_postgres::Opts {
            // zero-postgres combines this field with the port to form a socket address.
            host: if self.host.contains(':') {
                format!("[{}]", self.host)
            } else {
                self.host.clone()
            },
            socket: self.socket_path.clone(),
            port: self.port,
            user: self.user.clone(),
            database: Some(self.name.clone()),
            password: self.password.clone(),
            upgrade_to_unix_socket: false,
            client_timeout: zero_postgres::ClientTimeout {
                query: None,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    pub async fn connect_zero(&self) -> BenchResult<zero_postgres::tokio::Conn> {
        Ok(zero_postgres::tokio::Conn::new(self.zero_options()).await?)
    }
}
