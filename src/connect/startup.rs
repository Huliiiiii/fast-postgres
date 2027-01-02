use bytes::{Buf, BytesMut};
use postgres_protocol::authentication::md5_hash;
use postgres_protocol::authentication::sasl::{self, ScramSha256};
use postgres_protocol::message::backend::{
    AUTHENTICATION_TAG, BACKEND_KEY_DATA_TAG, ERROR_RESPONSE_TAG, NOTICE_RESPONSE_TAG,
    PARAMETER_STATUS_TAG, READY_FOR_QUERY_TAG,
};
use postgres_protocol::message::frontend;

use crate::error::{DatabaseError, ProtocolError};
use crate::wire;

use super::{ConnectError, StartupConfig};

pub(super) struct ScramBinding {
    pub(super) tls_server_end_point: Vec<u8>,
    pub(super) required: bool,
}

pub(super) struct ScramMechanisms {
    plain: bool,
    plus: bool,
}

impl ScramMechanisms {
    fn select(
        self,
        binding: Option<ScramBinding>,
    ) -> Result<(&'static str, sasl::ChannelBinding), ConnectError> {
        match binding {
            Some(binding) if self.plus => Ok((
                sasl::SCRAM_SHA_256_PLUS,
                sasl::ChannelBinding::tls_server_end_point(binding.tls_server_end_point),
            )),
            Some(binding) if binding.required => {
                Err(ConnectError::new("SCRAM-SHA-256-PLUS is required"))
            }
            Some(_) if self.plain => Ok((sasl::SCRAM_SHA_256, sasl::ChannelBinding::unrequested())),
            None if self.plain => Ok((sasl::SCRAM_SHA_256, sasl::ChannelBinding::unsupported())),
            _ => Err(ConnectError::new(
                "server offered no usable SCRAM mechanism",
            )),
        }
    }
}

fn parse_sasl_mechanisms(body: &[u8]) -> Result<ScramMechanisms, ProtocolError> {
    let mechanisms = body
        .strip_suffix(b"\0\0")
        .ok_or(ProtocolError::new("invalid SASL mechanism list"))?;
    let mut plain = false;
    let mut plus = false;
    for mechanism in mechanisms.split(|&byte| byte == 0) {
        if mechanism.is_empty() {
            return Err(ProtocolError::new("empty mechanism in SASL mechanism list"));
        }
        plain |= mechanism == sasl::SCRAM_SHA_256.as_bytes();
        plus |= mechanism == sasl::SCRAM_SHA_256_PLUS.as_bytes();
    }
    Ok(ScramMechanisms { plain, plus })
}

pub(super) enum AuthMessage<'a> {
    Ok,
    CleartextPassword,
    Md5Password([u8; 4]),
    Sasl(ScramMechanisms),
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
            (10, mechanisms) => Ok(Self::Sasl(parse_sasl_mechanisms(mechanisms)?)),
            (11, challenge) => Ok(Self::SaslContinue(challenge)),
            (12, verifier) => Ok(Self::SaslFinal(verifier)),
            (method, _) => Ok(Self::Unsupported(method)),
        }
    }
}

enum StartupServerMessage<'a> {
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
    fn parse(tag: u8, body: &'a [u8]) -> Result<Self, ConnectError> {
        let message = match tag {
            AUTHENTICATION_TAG => {
                let message = AuthMessage::parse(body).map_err(ConnectError::context(
                    "failed to decode a PostgreSQL authentication message",
                ))?;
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
        binding: Option<ScramBinding>,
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
    ReadHeader {
        startup: Startup<'a>,
        header: [u8; wire::HEADER_LEN],
    },
    ReadBody {
        startup: Startup<'a>,
        tag: u8,
        len: usize,
        body: Vec<u8>,
        filled: usize,
    },
    Ready,
}

pub(super) enum StartupIo<'a> {
    WriteAndFlush(&'a [u8]),
    ReadExact(&'a mut [u8], &'static str),
}

impl<'a> StartupAction<'a> {
    const fn read_header(startup: Startup<'a>) -> Self {
        Self::ReadHeader {
            startup,
            header: [0; wire::HEADER_LEN],
        }
    }

    pub(super) fn io(&mut self) -> Option<StartupIo<'_>> {
        match self {
            Self::Write { bytes, .. } => Some(StartupIo::WriteAndFlush(bytes)),
            Self::ReadHeader { header, .. } => Some(StartupIo::ReadExact(
                header,
                "failed to read the startup response header",
            )),
            Self::ReadBody { body, filled, .. } => Some(StartupIo::ReadExact(
                &mut body[*filled..],
                "failed to read the startup response body",
            )),
            Self::Ready => None,
        }
    }

    pub(super) fn advance(self) -> Result<Self, ConnectError> {
        let (startup, tag, len, mut body) = match self {
            Self::Write { startup, .. } => return Ok(Self::read_header(startup)),
            Self::ReadHeader { startup, header } => {
                let (tag, frame_len) = wire::parse_frame_header(&header)?
                    .expect("read_exact should have filled the startup response header");
                (startup, tag, frame_len - wire::HEADER_LEN, Vec::new())
            }
            Self::ReadBody {
                startup,
                tag,
                len,
                body,
                ..
            } => (startup, tag, len, body),
            Self::Ready => return Ok(Self::Ready),
        };

        let filled = body.len();
        if filled < len {
            const INITIAL_CHUNK_BYTES: usize = 1024;
            let chunk_len = filled.max(INITIAL_CHUNK_BYTES).min(len - filled);
            // Cap geometric growth at the declared length, including on 32-bit targets.
            body.reserve_exact(chunk_len);
            body.resize(filled + chunk_len, 0);
            return Ok(Self::ReadBody {
                startup,
                tag,
                len,
                body,
                filled,
            });
        }

        if tag == PARAMETER_STATUS_TAG {
            wire::validate_parameter_status(&body)?;
            return Ok(Self::read_header(startup));
        }
        startup.receive(StartupServerMessage::parse(tag, &body)?)
    }
}

impl<'a> Startup<'a> {
    pub(super) fn start(
        config: &'a StartupConfig,
        binding: Option<ScramBinding>,
    ) -> Result<StartupAction<'a>, ConnectError> {
        let mut bytes = BytesMut::new();
        let parameters = [
            ("user", config.user.as_str()),
            ("database", config.database.as_str()),
            ("client_encoding", "UTF8"),
        ];
        let application_name = config
            .application_name
            .as_deref()
            .map(|name| ("application_name", name));
        frontend::startup_message(parameters.into_iter().chain(application_name), &mut bytes)
            .map_err(ConnectError::context("failed to encode StartupMessage"))?;

        Ok(StartupAction::Write {
            bytes,
            startup: Self::Authenticate {
                user: &config.user,
                password: config.password.as_deref(),
                binding,
            },
        })
    }

    fn start_scram(
        password: &[u8],
        offered: ScramMechanisms,
        binding: Option<ScramBinding>,
    ) -> Result<StartupAction<'a>, ConnectError> {
        let (mechanism, channel_binding) = offered.select(binding)?;
        let scram = ScramSha256::new(password, channel_binding);
        let mut bytes = BytesMut::new();

        frontend::sasl_initial_response(mechanism, scram.message(), &mut bytes).map_err(
            ConnectError::context("failed to encode SASLInitialResponse"),
        )?;

        Ok(StartupAction::Write {
            bytes,
            startup: Self::ScramContinue(scram),
        })
    }

    fn authenticate(
        user: &str,
        password: Option<&str>,
        binding: Option<ScramBinding>,
        message: AuthMessage<'_>,
    ) -> Result<StartupAction<'a>, ConnectError> {
        if binding.as_ref().is_some_and(|binding| binding.required)
            && !matches!(message, AuthMessage::Sasl(_))
        {
            return Err(ConnectError::new("SCRAM-SHA-256-PLUS is required"));
        }

        let password = || {
            password.map(str::as_bytes).ok_or_else(|| {
                ConnectError::new("server requested a password but none was configured")
            })
        };

        let mut bytes = BytesMut::new();

        match message {
            AuthMessage::Ok => {
                return Ok(StartupAction::read_header(Self::AwaitingReadyForQuery));
            }
            AuthMessage::CleartextPassword => {
                frontend::password_message(password()?, &mut bytes)
                    .map_err(ConnectError::context("failed to encode PasswordMessage"))?;
            }
            AuthMessage::Md5Password(salt) => {
                let hash = md5_hash(user.as_bytes(), password()?, salt);
                frontend::password_message(hash.as_bytes(), &mut bytes)
                    .map_err(ConnectError::context("failed to encode PasswordMessage"))?;
            }
            AuthMessage::Sasl(offered) => return Self::start_scram(password()?, offered, binding),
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
        scram.update(challenge).map_err(ConnectError::context(
            "failed to process the server's SCRAM challenge",
        ))?;

        let mut bytes = BytesMut::new();
        frontend::sasl_response(scram.message(), &mut bytes)
            .map_err(ConnectError::context("failed to encode SASLResponse"))?;

        Ok(StartupAction::Write {
            bytes,
            startup: Self::ScramFinal(scram),
        })
    }

    fn finish_scram(
        mut scram: ScramSha256,
        verifier: &[u8],
    ) -> Result<StartupAction<'a>, ConnectError> {
        scram.finish(verifier).map_err(ConnectError::context(
            "failed to process the server's final SCRAM message",
        ))?;
        Ok(StartupAction::read_header(Self::AwaitingAuthenticationOk))
    }

    fn receive(self, message: StartupServerMessage<'_>) -> Result<StartupAction<'a>, ConnectError> {
        match message {
            StartupServerMessage::Error(error) => return Err(error.into()),
            StartupServerMessage::Notice => return Ok(StartupAction::read_header(self)),
            _ => {}
        }

        match self {
            Self::Authenticate {
                user,
                password,
                binding,
            } => match message {
                StartupServerMessage::Authentication(message) => {
                    Self::authenticate(user, password, binding, message)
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
                    Ok(StartupAction::read_header(Self::AwaitingReadyForQuery))
                }
                _ => Err(ConnectError::new("expected AuthenticationOk")),
            },
            Self::AwaitingReadyForQuery => match message {
                StartupServerMessage::BackendKeyData => {
                    Ok(StartupAction::read_header(Self::AwaitingReadyForQuery))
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
