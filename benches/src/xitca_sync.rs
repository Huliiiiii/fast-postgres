use std::future::IntoFuture;

use tokio::runtime::Builder;
use xitca_postgres::{Client, Config, Postgres};

use crate::database::{BenchResult, Database};

pub(crate) const DRIVER: &str = "xitca-postgres-sync";

pub(super) fn connect(database: &Database) -> BenchResult<Client> {
    let mut config = Config::new();
    if let Some(path) = database.socket_path() {
        config.host_path(path);
    } else {
        config.host(&database.host);
    }
    config
        .port(database.port)
        .user(&database.user)
        .dbname(&database.name);
    if let Some(password) = &database.password {
        config.password(password);
    }

    let runtime = Builder::new_current_thread().enable_all().build()?;
    let (client, driver) = runtime.block_on(Postgres::new(config).connect())?;
    // Blocking requests wait on the I/O driver, which runs until the client drops.
    std::thread::Builder::new().spawn(move || {
        runtime
            .block_on(driver.into_future())
            .expect("the benchmark connection should remain available while in use");
    })?;
    Ok(client)
}
