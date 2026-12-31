mod prepared;
mod queries;
mod startup;
mod streaming;
#[cfg(all(feature = "smol", feature = "tls"))]
mod tls;
mod transactions;

use std::future::Future;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::ops::AsyncFnOnce;
use std::pin::pin;
use std::time::Duration;

use async_io::{Async, Timer};
use asyncband::mpsc::{self, UnboundedSender};
use bytes::{BufMut, BytesMut};
use fast_postgres::postgres_types::Type;
use fast_postgres::{Client, ConnectError, Driver, StartupConfig};
use futures_executor::block_on;
use futures_util::future::{Either, select};
use futures_util::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use futures_util::stream::{StreamExt, unfold};

const DEADLINE: Duration = Duration::from_secs(5);

async fn or<T>(first: impl Future<Output = T>, second: impl Future<Output = T>) -> T {
    match select(pin!(first), pin!(second)).await {
        Either::Left((output, _)) | Either::Right((output, _)) => output,
    }
}

async fn timeout<T>(duration: Duration, future: impl Future<Output = T>) -> Option<T> {
    or(async { Some(future.await) }, async {
        Timer::after(duration).await;
        None
    })
    .await
}

fn run_with_drivers(test: impl AsyncFnOnce(UnboundedSender<Driver>)) -> Option<()> {
    let (driver_tx, driver_rx) = mpsc::unbounded();
    let drive_connections = unfold(driver_rx, |mut driver_rx| async {
        driver_rx
            .recv()
            .await
            .ok()
            .map(|driver| (driver, driver_rx))
    })
    .for_each_concurrent(None, |driver| driver);

    block_on(timeout(DEADLINE, async {
        futures_util::join!(test(driver_tx), drive_connections);
    }))
}

fn run_with_peer(client: impl AsyncFnOnce(Client), server: impl AsyncFnOnce(Peer)) -> Option<()> {
    run_with_drivers(async |driver_tx| {
        let (address, listener) = listener();
        futures_util::join!(
            async { client(connect(address, &driver_tx).await.unwrap()).await },
            async { server(Peer::accept(&listener).await).await },
        );
    })
}

fn listener() -> (SocketAddr, Async<TcpListener>) {
    let listener = Async::<TcpListener>::bind(([127, 0, 0, 1], 0)).unwrap();
    (listener.get_ref().local_addr().unwrap(), listener)
}

fn startup_config() -> StartupConfig {
    StartupConfig {
        user: "user".into(),
        database: "database".into(),
        password: None,
        application_name: None,
    }
}

async fn connect(
    address: SocketAddr,
    driver_tx: &UnboundedSender<Driver>,
) -> Result<Client, ConnectError> {
    let socket = Async::<TcpStream>::connect(address).await?;
    socket.get_ref().set_nodelay(true)?;
    let (client, driver) = startup_config()
        .connect_on(socket, |deadline| async move {
            Timer::at(deadline).await;
        })
        .await?;
    assert!(driver_tx.send(driver).is_ok(), "driver receiver closed");
    Ok(client)
}

fn append_backend_frame(frame: &mut Vec<u8>, tag: u8, body: &[u8]) {
    frame.push(tag);
    frame.extend_from_slice(&(4 + u32::try_from(body.len()).unwrap()).to_be_bytes());
    frame.extend_from_slice(body);
}

fn int4_row(value: i32) -> [u8; 10] {
    let mut body = [0; 10];
    let mut bytes = body.as_mut_slice();
    bytes.put_u16(1);
    bytes.put_i32(4);
    bytes.put_i32(value);
    body
}

struct Peer<S = Async<TcpStream>>(S);

impl<S: AsyncRead + AsyncWrite + Unpin> Peer<S> {
    async fn read_body(&mut self) -> Vec<u8> {
        let mut length = [0; 4];
        self.0.read_exact(&mut length).await.unwrap();
        let length = u32::from_be_bytes(length);
        assert!(
            (4..=1024).contains(&length),
            "unexpected frontend frame length {length}"
        );
        let mut body = vec![0; (length - 4) as usize];
        self.0.read_exact(&mut body).await.unwrap();
        body
    }

    async fn send(&mut self, tag: u8, body: &[u8]) {
        let mut frame = Vec::with_capacity(5 + body.len());
        append_backend_frame(&mut frame, tag, body);
        self.0.write_all(&frame).await.unwrap();
    }

    async fn sasl_initial_response(&mut self, mechanism: &str) -> String {
        let response = self.read(b'p').await;
        let mut fields = response.splitn(2, |&byte| byte == 0);
        assert_eq!(fields.next().unwrap(), mechanism.as_bytes());
        let (length, message) = fields.next().unwrap().split_first_chunk::<4>().unwrap();
        assert_eq!(u32::from_be_bytes(*length) as usize, message.len());
        str::from_utf8(message).unwrap().to_owned()
    }

    async fn read(&mut self, expected_tag: u8) -> Vec<u8> {
        let mut tag = [0];
        self.0.read_exact(&mut tag).await.unwrap();
        assert_eq!(char::from(tag[0]), char::from(expected_tag));
        self.read_body().await
    }
}

impl Peer {
    async fn accept_startup(listener: &Async<TcpListener>) -> Self {
        let (socket, _) = listener.accept().await.unwrap();
        socket.get_ref().set_nodelay(true).unwrap();
        let mut peer = Self(socket);
        let startup = peer.read_body().await;
        let mut fields = startup[4..].split(|&byte| byte == 0);
        assert!(
            std::iter::from_fn(|| Some((fields.next()?, fields.next()?)))
                .any(|(key, value)| key == b"client_encoding" && value == b"UTF8")
        );
        peer
    }

    async fn authentication_ok(&mut self) {
        self.send(b'R', &0u32.to_be_bytes()).await;
    }

    async fn accept(listener: &Async<TcpListener>) -> Self {
        let mut peer = Self::accept_startup(listener).await;
        peer.authentication_ok().await;
        peer.send(b'S', b"client_encoding\0UTF8\0").await;
        peer.send(b'Z', b"I").await;
        peer
    }

    async fn expect_closed(&mut self) {
        assert_eq!(self.0.read(&mut [0]).await.unwrap(), 0);
    }

    async fn simple(&mut self, sql: &[u8]) {
        assert_eq!(self.read(b'Q').await.strip_suffix(b"\0"), Some(sql));
    }

    async fn parse_and_bind(&mut self, sql: &[u8]) {
        let parse = self.read(b'P').await;
        assert_eq!(
            parse
                .strip_prefix(b"\0")
                .and_then(|body| body.strip_suffix(b"\0\0\0")),
            Some(sql)
        );
        self.read(b'B').await;
    }

    async fn execute_and_sync(&mut self) {
        self.read(b'E').await;
        assert!(self.read(b'S').await.is_empty());
    }

    async fn extended(&mut self, sql: &[u8]) {
        self.parse_and_bind(sql).await;
        self.read(b'D').await;
        self.execute_and_sync().await;
    }

    async fn prepare(&mut self, sql_and_types: &[u8]) -> Vec<u8> {
        let mut parse = self.read(b'P').await;
        let name_len = parse.iter().position(|&byte| byte == 0).unwrap() + 1;
        assert!(name_len > 1);
        assert_eq!(&parse[name_len..], sql_and_types);
        let describe = self.read(b'D').await;
        assert_eq!(describe.split_first(), Some((&b'S', &parse[..name_len])));
        assert!(self.read(b'S').await.is_empty());
        parse.truncate(name_len);
        parse
    }

    async fn execute(&mut self, sql: &[u8], tag: &[u8]) {
        self.parse_and_bind(sql).await;
        self.execute_and_sync().await;
        self.send(b'1', b"").await;
        self.send(b'2', b"").await;
        self.command(tag, b"I").await;
    }

    async fn command(&mut self, tag: &[u8], status: &[u8]) {
        self.send(b'C', tag).await;
        self.send(b'Z', status).await;
    }

    async fn start_rows(&mut self, ty: Type, size: i16, format: i16) {
        self.send(b'1', b"").await;
        self.send(b'2', b"").await;
        self.describe_value(ty, size, format).await;
    }

    async fn describe_value(&mut self, ty: Type, size: i16, format: i16) {
        let mut columns = BytesMut::new();
        columns.put_u16(1);
        columns.extend_from_slice(b"value\0");
        columns.put_u32(0); // table OID
        columns.put_i16(0); // attribute number
        columns.put_u32(ty.oid());
        columns.put_i16(size);
        columns.put_i32(-1); // type modifier
        columns.put_i16(format);
        self.send(b'T', &columns).await;
    }

    async fn update(&mut self, tag: &[u8]) {
        self.send(b'1', b"").await;
        self.send(b'2', b"").await;
        self.send(b'n', b"").await;
        self.command(tag, b"I").await;
    }
}
