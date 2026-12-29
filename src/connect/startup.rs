use bytes::{Buf, BytesMut};
use postgres_protocol::authentication::md5_hash;
use postgres_protocol::authentication::sasl::{self, ChannelBinding, ScramSha256};
use postgres_protocol::message::backend::{
    AUTHENTICATION_TAG, BACKEND_KEY_DATA_TAG, ERROR_RESPONSE_TAG, NOTICE_RESPONSE_TAG,
    READY_FOR_QUERY_TAG,
};
use postgres_protocol::message::frontend;

use crate::error::{DatabaseError, ProtocolError};
use crate::wire;

use super::ConnectError;

fn parse_sasl_mechanisms(body: &[u8]) -> Result<bool, ProtocolError> {
    let mechanisms = body
        .strip_suffix(b"\0\0")
        .ok_or(ProtocolError::new("invalid SASL mechanism list"))?;
    let mut offers_scram_sha256 = false;
    for mechanism in mechanisms.split(|&byte| byte == 0) {
        if mechanism.is_empty() {
            return Err(ProtocolError::new("empty mechanism in SASL mechanism list"));
        }
        offers_scram_sha256 |= mechanism == sasl::SCRAM_SHA_256.as_bytes();
    }
    Ok(offers_scram_sha256)
}

pub(super) enum AuthMessage<'a> {
    Ok,
    CleartextPassword,
    Md5Password([u8; 4]),
    Sasl { offers_scram_sha256: bool },
    SaslContinue(&'a [u8]),
    SaslFinal(&'a [u8]),
    Unsupported(i32),
}

impl<'a> AuthMessage<'a> {
    fn parse(mut body: &'a [u8]) -> Result<Self, ProtocolError> {
        let method = body.try_get_i32().map_err(|source| {
            ProtocolError::with_source("truncated authentication method code", source)
        })?;
        match (method, body) {
            (0, []) => Ok(Self::Ok),
            (3, []) => Ok(Self::CleartextPassword),
            (5, &[a, b, c, d]) => Ok(Self::Md5Password([a, b, c, d])),
            (0, _) => Err(ProtocolError::new("trailing data in AuthenticationOk")),
            (3, _) => Err(ProtocolError::new(
                "trailing data in AuthenticationCleartextPassword",
            )),
            (5, _) => Err(ProtocolError::new(
                "invalid AuthenticationMD5Password salt length",
            )),
            (10, mechanisms) => Ok(Self::Sasl {
                offers_scram_sha256: parse_sasl_mechanisms(mechanisms)?,
            }),
            (11, challenge) => Ok(Self::SaslContinue(challenge)),
            (12, verifier) => Ok(Self::SaslFinal(verifier)),
            (method, _) => Ok(Self::Unsupported(method)),
        }
    }
}

pub(super) enum StartupServerMessage<'a> {
    Authentication(AuthMessage<'a>),
    Error(DatabaseError),
    /// PostgreSQL sent a diagnostic, such as a warning. The driver continues waiting in the same startup phase.
    Notice,
    /// After authentication, PostgreSQL sends the backend PID and secret key used to cancel a query.
    /// The driver accepts this message while waiting for readiness and discards the credentials.
    BackendKeyData,
    ReadyForQuery(wire::TransactionStatus),
    Unexpected,
}

impl<'a> StartupServerMessage<'a> {
    pub(super) fn parse(tag: u8, body: &'a [u8]) -> Result<Self, ConnectError> {
        let message = match tag {
            AUTHENTICATION_TAG => {
                let message = AuthMessage::parse(body).map_err(|source| {
                    ConnectError::with_source(
                        "failed to decode a PostgreSQL authentication message",
                        source,
                    )
                })?;
                Self::Authentication(message)
            }
            ERROR_RESPONSE_TAG => {
                let (error, _) = wire::parse_error(body)?;
                Self::Error(error)
            }
            NOTICE_RESPONSE_TAG => Self::Notice,
            BACKEND_KEY_DATA_TAG => Self::BackendKeyData,
            READY_FOR_QUERY_TAG => {
                Self::ReadyForQuery(wire::TransactionStatus::parse_ready_for_query(body)?)
            }
            _ => Self::Unexpected,
        };
        Ok(message)
    }
}

pub(super) enum Startup<'a> {
    Authenticate {
        user: &'a str,
        password: Option<&'a str>,
    },
    ScramContinue(ScramSha256),
    ScramFinal(ScramSha256),
    AwaitingAuthenticationOk,
    AwaitingReadyForQuery,
}

pub(super) enum StartupAction<'a> {
    Write {
        bytes: BytesMut,
        startup: Startup<'a>,
    },
    Read(Startup<'a>),
    Ready,
}

impl<'a> Startup<'a> {
    pub(super) fn start(
        user: &'a str,
        database: &str,
        password: Option<&'a str>,
    ) -> Result<StartupAction<'a>, ConnectError> {
        let mut bytes = BytesMut::new();
        frontend::startup_message(
            [
                ("user", user),
                ("database", database),
                ("client_encoding", "UTF8"),
            ],
            &mut bytes,
        )
        .map_err(|source| ConnectError::with_source("failed to encode StartupMessage", source))?;

        Ok(StartupAction::Write {
            bytes,
            startup: Self::Authenticate { user, password },
        })
    }

    fn start_scram(password: &[u8]) -> Result<StartupAction<'a>, ConnectError> {
        let scram = ScramSha256::new(password, ChannelBinding::unsupported());
        let mut bytes = BytesMut::new();

        frontend::sasl_initial_response(sasl::SCRAM_SHA_256, scram.message(), &mut bytes).map_err(
            |source| ConnectError::with_source("failed to encode SASLInitialResponse", source),
        )?;

        Ok(StartupAction::Write {
            bytes,
            startup: Self::ScramContinue(scram),
        })
    }

    fn authenticate(
        user: &str,
        password: Option<&str>,
        message: AuthMessage<'_>,
    ) -> Result<StartupAction<'a>, ConnectError> {
        let password = || {
            password.map(str::as_bytes).ok_or_else(|| {
                ConnectError::new("server requested a password but none was configured")
            })
        };

        let mut bytes = BytesMut::new();

        match message {
            AuthMessage::Ok => {
                return Ok(StartupAction::Read(Self::AwaitingReadyForQuery));
            }
            AuthMessage::CleartextPassword => {
                frontend::password_message(password()?, &mut bytes).map_err(|source| {
                    ConnectError::with_source("failed to encode PasswordMessage", source)
                })?;
            }
            AuthMessage::Md5Password(salt) => {
                let hash = md5_hash(user.as_bytes(), password()?, salt);
                frontend::password_message(hash.as_bytes(), &mut bytes).map_err(|source| {
                    ConnectError::with_source("failed to encode PasswordMessage", source)
                })?;
            }
            AuthMessage::Sasl {
                offers_scram_sha256,
            } => {
                let password = password()?;
                if !offers_scram_sha256 {
                    return Err(ConnectError::new(
                        "server did not advertise SCRAM-SHA-256, the only SASL mechanism supported by this driver",
                    ));
                }
                return Self::start_scram(password);
            }
            AuthMessage::SaslContinue(_) | AuthMessage::SaslFinal(_) => {
                return Err(ConnectError::new("unexpected SCRAM authentication message"));
            }
            AuthMessage::Unsupported(method) => {
                return Err(ConnectError::new(format!(
                    "unsupported authentication method {method} for this PostgreSQL driver"
                )));
            }
        }

        Ok(StartupAction::Write {
            bytes,
            startup: Self::AwaitingAuthenticationOk,
        })
    }

    fn continue_scram(
        mut scram: ScramSha256,
        challenge: &[u8],
    ) -> Result<StartupAction<'a>, ConnectError> {
        scram.update(challenge).map_err(|source| {
            ConnectError::with_source("failed to process the server's SCRAM challenge", source)
        })?;

        let mut bytes = BytesMut::new();
        frontend::sasl_response(scram.message(), &mut bytes)
            .map_err(|source| ConnectError::with_source("failed to encode SASLResponse", source))?;

        Ok(StartupAction::Write {
            bytes,
            startup: Self::ScramFinal(scram),
        })
    }

    fn finish_scram(
        mut scram: ScramSha256,
        verifier: &[u8],
    ) -> Result<StartupAction<'a>, ConnectError> {
        scram.finish(verifier).map_err(|source| {
            ConnectError::with_source("failed to process the server's final SCRAM message", source)
        })?;
        Ok(StartupAction::Read(Self::AwaitingAuthenticationOk))
    }

    pub(super) fn receive(
        self,
        message: StartupServerMessage<'_>,
    ) -> Result<StartupAction<'a>, ConnectError> {
        match message {
            StartupServerMessage::Error(error) => return Err(error.into()),
            StartupServerMessage::Notice => return Ok(StartupAction::Read(self)),
            _ => {}
        }

        match self {
            Self::Authenticate { user, password } => match message {
                StartupServerMessage::Authentication(message) => {
                    Self::authenticate(user, password, message)
                }
                _ => Err(ConnectError::new("expected an authentication message")),
            },
            Self::ScramContinue(scram) => match message {
                StartupServerMessage::Authentication(AuthMessage::SaslContinue(challenge)) => {
                    Self::continue_scram(scram, challenge)
                }
                _ => Err(ConnectError::new("expected AuthenticationSASLContinue")),
            },
            Self::ScramFinal(scram) => match message {
                StartupServerMessage::Authentication(AuthMessage::SaslFinal(verifier)) => {
                    Self::finish_scram(scram, verifier)
                }
                _ => Err(ConnectError::new("expected AuthenticationSASLFinal")),
            },
            Self::AwaitingAuthenticationOk => match message {
                StartupServerMessage::Authentication(AuthMessage::Ok) => {
                    Ok(StartupAction::Read(Self::AwaitingReadyForQuery))
                }
                _ => Err(ConnectError::new("expected AuthenticationOk")),
            },
            Self::AwaitingReadyForQuery => match message {
                StartupServerMessage::BackendKeyData => {
                    Ok(StartupAction::Read(Self::AwaitingReadyForQuery))
                }
                StartupServerMessage::ReadyForQuery(wire::TransactionStatus::Idle) => {
                    Ok(StartupAction::Ready)
                }
                StartupServerMessage::ReadyForQuery(wire::TransactionStatus::InTransaction) => {
                    Err(ConnectError::new(
                        "expected an idle session after authentication, but ReadyForQuery reported an active transaction",
                    ))
                }
                StartupServerMessage::ReadyForQuery(wire::TransactionStatus::Failed) => {
                    Err(ConnectError::new(
                        "expected an idle session after authentication, but ReadyForQuery reported a failed transaction",
                    ))
                }
                _ => Err(ConnectError::new(
                    "expected ReadyForQuery during connection setup",
                )),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::io;

    use super::*;

    fn receive<'a>(
        startup: Startup<'a>,
        tag: u8,
        body: &[u8],
    ) -> Result<StartupAction<'a>, ConnectError> {
        startup.receive(StartupServerMessage::parse(tag, body)?)
    }

    #[test]
    fn scram_start_distinguishes_malformed_authentication_from_wrong_phase() {
        for (tag, body, malformed) in [
            (AUTHENTICATION_TAG, &b"\0\0\0"[..], true),
            (AUTHENTICATION_TAG, b"\0\0\0\x05\x2a\x3d\x8f", true),
            (AUTHENTICATION_TAG, b"\0\0\0\x05\x2a\x3d\x8f\xe0", false),
            (READY_FOR_QUERY_TAG, b"I", false),
        ] {
            let StartupAction::Write { startup, .. } =
                Startup::start("user", "db", Some("password")).unwrap()
            else {
                panic!("expected StartupMessage");
            };
            let StartupAction::Write { startup, .. } =
                receive(startup, AUTHENTICATION_TAG, b"\0\0\0\x0aSCRAM-SHA-256\0\0").unwrap()
            else {
                panic!("expected SASLInitialResponse");
            };
            let Err(error) = receive(startup, tag, body) else {
                panic!("expected SCRAM startup to reject message {tag:?} with body {body:?}");
            };
            if malformed {
                assert!(
                    error
                        .source()
                        .is_some_and(|source| source.is::<ProtocolError>())
                );
            } else {
                assert!(error.source().is_none());
            }
        }
    }

    #[test]
    fn invalid_scram_challenge_retains_the_authentication_cause() {
        let StartupAction::Write { startup, .. } =
            Startup::start("user", "db", Some("password")).unwrap()
        else {
            panic!("expected StartupMessage");
        };
        let StartupAction::Write { startup, .. } =
            receive(startup, AUTHENTICATION_TAG, b"\0\0\0\x0aSCRAM-SHA-256\0\0").unwrap()
        else {
            panic!("expected SASLInitialResponse");
        };
        let Err(error) = receive(startup, AUTHENTICATION_TAG, b"\0\0\0\x0b\xff") else {
            panic!("expected an authentication error");
        };
        let cause = error
            .source()
            .and_then(|source| source.downcast_ref::<io::Error>())
            .expect("the invalid SCRAM challenge must expose the authentication I/O error");
        assert_eq!(cause.kind(), io::ErrorKind::InvalidInput);
        assert!(cause.get_ref().unwrap().is::<std::str::Utf8Error>());
    }

    #[test]
    fn password_authentication_sends_the_requested_response_and_waits_for_ready() {
        let respond = |challenge: &[u8]| {
            let StartupAction::Write { startup, .. } =
                Startup::start("md5_user", "db", Some("password")).unwrap()
            else {
                panic!("expected StartupMessage");
            };
            let StartupAction::Write { bytes, startup } =
                receive(startup, AUTHENTICATION_TAG, challenge).unwrap()
            else {
                panic!("expected PasswordMessage");
            };
            (bytes, startup)
        };

        let cases: [(&[u8], &[u8]); 2] = [
            (b"\0\0\0\x03", b"p\0\0\0\x0dpassword\0"),
            // MD5 vector from postgres-protocol's authentication tests.
            (
                b"\0\0\0\x05\x2a\x3d\x8f\xe0",
                b"p\0\0\0\x28md562af4dd09bbb41884907a838a3233294\0",
            ),
        ];
        for (challenge, expected) in cases {
            let (bytes, startup) = respond(challenge);
            assert_eq!(bytes.as_ref(), expected);

            assert!(receive(startup, READY_FOR_QUERY_TAG, b"I").is_err());

            let (_, startup) = respond(challenge);
            let StartupAction::Read(startup) =
                receive(startup, AUTHENTICATION_TAG, b"\0\0\0\0").unwrap()
            else {
                panic!("expected startup to wait for ReadyForQuery");
            };
            assert!(matches!(
                receive(startup, READY_FOR_QUERY_TAG, b"I").unwrap(),
                StartupAction::Ready
            ));
        }
    }
}
