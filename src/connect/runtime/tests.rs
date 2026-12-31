use std::cell::RefCell;
use std::error::Error as _;
use std::future::{pending, ready};
use std::io;
use std::net::SocketAddr;

use futures_executor::block_on;
use futures_util::io::Cursor;

use super::{AttemptError, Config};

#[test]
fn startup_failure_stops_address_retries() {
    let config = Config::from_url("postgres://user@localhost?sslmode=disable").unwrap();
    let addresses = [1, 2, 3].map(|n| SocketAddr::from(([127, 0, 0, n], 5432)));
    let attempts = RefCell::new(Vec::new());
    let connect = |address| {
        attempts.borrow_mut().push(address);
        if address == addresses[0] {
            ready(Err(AttemptError::Connect(
                io::ErrorKind::ConnectionRefused.into(),
            )))
        } else {
            ready(Ok(Cursor::new(Vec::new())))
        }
    };

    let error = block_on(config.connect_addresses(addresses, connect, None, |_| pending()))
        .err()
        .expect("the second address closed before sending a startup response");
    assert_eq!(attempts.into_inner(), addresses[..2]);
    let cause = error.source().unwrap().downcast_ref::<io::Error>().unwrap();
    assert_eq!(cause.kind(), io::ErrorKind::UnexpectedEof);
}
