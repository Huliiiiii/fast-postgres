use std::error::Error;
use std::net::TcpStream;

use tinypg::blocking;

use crate::fixtures;

pub fn connect() -> Result<blocking::Client<TcpStream>, Box<dyn Error>> {
    let socket = TcpStream::connect(("127.0.0.1", fixtures::fixture_port()))?;
    Ok(fixtures::startup_config().connect_blocking_on(socket)?)
}
