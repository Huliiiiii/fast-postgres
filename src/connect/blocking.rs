use std::io::{self, Read, Write};
use std::net::ToSocketAddrs;
use std::time::{Duration, Instant};

use socket2::{SockAddr, Socket, Type};

use crate::blocking::Client;

use super::runtime::{AttemptError, ConnectionAttempts, HOST_RESOLUTION_FAILED, Tls};
#[cfg(unix)]
use super::runtime::{connect_deadline, unix_socket_path};
use super::{Config, ConnectError, Endpoint, Startup, start_blocking_on};

impl Config {
    /// Connects to PostgreSQL and returns a blocking client.
    pub fn connect_blocking(&self) -> Result<Client<Stream>, ConnectError> {
        let stream = match &self.endpoint {
            Endpoint::Tcp { host, port, tls } => {
                let addresses = (host.as_str(), *port)
                    .to_socket_addrs()
                    .map_err(ConnectError::context(HOST_RESOLUTION_FAILED))?;
                let mut attempts = ConnectionAttempts::new(addresses, self.connect_timeout)?;
                loop {
                    let (address, deadline) = attempts.begin();
                    match self.connect_socket(&SockAddr::from(address), tls.as_ref(), deadline) {
                        Ok(stream) => break stream,
                        Err(error) => attempts.retry(error)?,
                    }
                }
            }
            #[cfg(unix)]
            Endpoint::Unix { directory, port } => {
                let path = unix_socket_path(directory, *port);
                let address = SockAddr::unix(&path)?;
                self.connect_socket(&address, None, connect_deadline(self.connect_timeout))
                    .map_err(|error| error.at_address(path, &mut String::new()))?
            }
        };
        Ok(Client::attach(stream, Some(Stream::set_deadline)))
    }

    fn connect_socket(
        &self,
        address: &SockAddr,
        tls: Option<&Tls>,
        deadline: Option<Instant>,
    ) -> Result<Stream, AttemptError> {
        let socket =
            Socket::new(address.domain(), Type::STREAM, None).map_err(AttemptError::Connect)?;
        let result = match deadline {
            Some(deadline) => {
                let timeout = remaining(deadline).map_err(|_| AttemptError::Timeout)?;
                socket.connect_timeout(address, timeout)
            }
            None => socket.connect(address),
        };
        if let Err(error) = result {
            return Err(if error.kind() == io::ErrorKind::TimedOut {
                AttemptError::Timeout
            } else {
                AttemptError::Connect(error)
            });
        }
        if address.as_socket().is_some() {
            socket
                .set_tcp_nodelay(true)
                .map_err(AttemptError::SetNoDelay)?;
        }

        let stream = self.start_blocking(
            TimedSocket {
                inner: socket,
                deadline,
            },
            tls,
        );
        if deadline.is_some_and(|deadline| deadline <= Instant::now()) {
            return Err(AttemptError::Timeout);
        }
        let mut stream = stream.map_err(AttemptError::Stop)?;
        stream
            .set_deadline(None)
            .map_err(|error| AttemptError::Stop(error.into()))?;
        Ok(stream)
    }

    fn start_blocking(
        &self,
        stream: TimedSocket,
        tls: Option<&Tls>,
    ) -> Result<Stream, ConnectError> {
        let mut stream = Stream {
            socket: stream,
            #[cfg(feature = "tls")]
            tls: None,
        };
        let binding = match tls {
            #[cfg(feature = "tls")]
            Some(tls) => {
                let (session, binding) = tls.connect_blocking(&mut stream.socket)?;
                stream.tls = Some(Box::new(session));
                binding
            }
            _ => None,
        };
        start_blocking_on(&mut stream, Startup::start(&self.startup, binding)?)?;
        Ok(stream)
    }
}

fn remaining(deadline: Instant) -> io::Result<Duration> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|timeout| !timeout.is_zero())
        .map(|timeout| timeout.max(Duration::from_millis(1)))
        .ok_or_else(|| io::ErrorKind::TimedOut.into())
}

struct TimedSocket {
    inner: Socket,
    deadline: Option<Instant>,
}

impl Read for TimedSocket {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if let Some(deadline) = self.deadline {
            self.inner.set_read_timeout(Some(remaining(deadline)?))?;
        }
        self.inner.read(buf)
    }
}

impl Write for TimedSocket {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if let Some(deadline) = self.deadline {
            self.inner.set_write_timeout(Some(remaining(deadline)?))?;
        }
        self.inner.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// The blocking transport used by [`Config::connect_blocking`].
pub struct Stream {
    socket: TimedSocket,
    #[cfg(feature = "tls")]
    tls: Option<Box<rustls::ClientConnection>>,
}

impl Stream {
    fn set_deadline(&mut self, deadline: Option<Instant>) -> io::Result<()> {
        if self.socket.deadline.is_some() && deadline.is_none() {
            self.socket.inner.set_read_timeout(None)?;
            self.socket.inner.set_write_timeout(None)?;
        }
        self.socket.deadline = deadline;
        Ok(())
    }
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        #[cfg(feature = "tls")]
        if let Some(session) = self.tls.as_deref_mut() {
            return rustls::Stream::new(session, &mut self.socket).read(buf);
        }
        self.socket.read(buf)
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        #[cfg(feature = "tls")]
        if let Some(session) = self.tls.as_deref_mut() {
            return rustls::Stream::new(session, &mut self.socket).write(buf);
        }
        self.socket.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        #[cfg(feature = "tls")]
        if let Some(session) = self.tls.as_deref_mut() {
            return rustls::Stream::new(session, &mut self.socket).flush();
        }
        self.socket.flush()
    }
}
