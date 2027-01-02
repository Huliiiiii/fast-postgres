#![cfg(any(async_runtime, feature = "blocking"))]

use std::time::Duration;

use tinypg::{Config, Endpoint};

#[test]
fn url_preserves_escaped_delimiters_in_each_component() {
    let config = Config::from_url(
        "postgres://a%3Ab:p%40ss+%25@[::1]:5433/a%2Fb%20%C3%A9?\
         sslmode=disable&application_name=a%26b%3Dc&",
    )
    .unwrap();
    assert_eq!(config.startup.user, "a:b");
    assert_eq!(config.startup.password.as_deref(), Some("p@ss+%"));
    assert_eq!(config.startup.database, "a/b é");
    assert_eq!(config.startup.application_name.as_deref(), Some("a&b=c"));
    assert!(matches!(
        config.endpoint,
        Endpoint::Tcp { host, port: 5433, tls: None } if host == "::1"
    ));
}

#[test]
fn only_positive_connect_timeouts_limit_connection_attempts() {
    for (value, expected) in [
        ("-1", None),
        ("0", None),
        ("1", Some(Duration::from_secs(1))),
        ("%20+30%0B", Some(Duration::from_secs(30))),
    ] {
        let url = format!("postgres://u@host?sslmode=disable&connect_timeout={value}");
        assert_eq!(Config::from_url(&url).unwrap().connect_timeout, expected);
    }
}

#[test]
fn url_rejects_invalid_escapes_and_options() {
    for url in [
        "postgres://u:%GG@host/db?sslmode=disable",
        "postgres://u:%FF@host/db?sslmode=disable",
        "postgres://u@host/db%00?sslmode=disable",
        "postgres://u@host/db?sslmode=disable&sslmode=disable",
        "postgres://u@host/db?sslmode=disable&application_name=a&application%5Fname=b",
        "postgres://u@host/db?sslmode=disable&connect_timeout=0&connect_timeout=5",
        "postgres://u@host/db?sslmode=disable&connect_timeout=1.5",
        "postgres://u@host/db?sslmode=disable&connect_timeout=2147483648",
        "postgres://u@host/db?sslmode=disable&&application_name=test",
        "postgres://u@host/db?sslmode=disable&channel_binding=disable&channel_binding=prefer",
        "postgres://u@host/db?sslmode=disable&channel_binding=require",
        "postgres://u@host/db?sslmode=disable&sslrootcert=ca.pem",
        "postgres://u@host/db?sslmode=disable&unknown=value",
        "postgres://u@host/db?sslmode=disable&port=5433",
        "postgres://u@host/db?sslmode=prefer",
    ] {
        assert!(Config::from_url(url).is_err(), "{url}");
    }
}

#[cfg(not(feature = "tls"))]
#[test]
fn urls_require_explicit_plaintext_without_tls_support() {
    assert!(Config::from_url("postgresql://app@localhost").is_err());
    assert!(Config::from_url("postgresql://app@localhost?sslmode=require").is_err());
}

#[cfg(feature = "tls")]
#[test]
fn url_rejects_invalid_tls_server_names() {
    use std::error::Error;

    let Err(error) = Config::from_url("postgres://app@db..example") else {
        panic!("expected a configuration error for an invalid TLS server name");
    };
    let cause = error.source().unwrap();
    assert!(cause.is::<rustls::pki_types::InvalidDnsNameError>());
}

#[cfg(feature = "tls")]
#[test]
fn system_root_option_is_rejected_before_opening_a_local_file() {
    use std::error::Error;

    let Err(error) = Config::from_url("postgres://app@db.example?sslrootcert=system") else {
        panic!("system roots are unsupported");
    };
    assert!(error.source().is_none());
}

#[cfg(feature = "tls")]
#[test]
fn urls_default_to_verified_tls_and_honor_channel_binding_policy() {
    use tinypg::ChannelBinding;

    for (url, policy) in [
        ("postgresql://app@db.example", ChannelBinding::Prefer),
        ("postgresql://app@db.example?", ChannelBinding::Prefer),
        (
            "postgresql://app@db.example?sslmode=require&channel_binding=require",
            ChannelBinding::Require,
        ),
        (
            "postgresql://app@db.example?sslmode=verify-full&channel_binding=disable",
            ChannelBinding::Disable,
        ),
    ] {
        let config = Config::from_url(url).unwrap();
        assert_eq!(config.startup.database, "app");
        assert!(matches!(
            config.endpoint,
            Endpoint::Tcp { host, port: 5432, tls: Some(tls) }
                if host == "db.example" && tls.server_name.to_str() == host && tls.channel_binding == policy
        ));
    }
}
