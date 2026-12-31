use std::env;
use std::error::Error;

use fast_postgres::params::{Bool, Int4, Text};
use fast_postgres::{Config, Endpoint, StartupConfig};
use smol::stream::StreamExt;

#[allow(unused)]
#[derive(Debug)]
struct Task {
    id: i32,
    title: String,
}

async fn run() -> Result<(), Box<dyn Error>> {
    let host = env::var("PGHOST").unwrap_or_else(|_| "127.0.0.1".into());
    let port = env::var("PGPORT").unwrap_or_else(|_| "5432".into());
    let user = env::var("PGUSER").unwrap_or_else(|_| "postgres".into());
    let database = env::var("PGDATABASE").unwrap_or_else(|_| "postgres".into());
    let config = Config {
        connect_timeout: None,
        endpoint: Endpoint::Tcp {
            host,
            port: port.parse()?,
            tls: None,
        },
        startup: StartupConfig {
            user,
            database,
            password: env::var("PGPASSWORD").ok(),
            application_name: None,
        },
    };
    let client = config.connect_smol().await?;

    client
        .execute(
            "CREATE TEMP TABLE example_tasks (id int4 PRIMARY KEY, title text NOT NULL, done bool NOT NULL)",
            (),
        )
        .await?;

    let insert = client
        .prepare::<(Int4, Text, Bool)>(
            "INSERT INTO example_tasks (id, title, done) VALUES ($1, $2, $3)",
        )
        .await?;
    let mut inserted = 0;
    for task in [(1, "Buy coffee", false), (2, "Set up PostgreSQL", true)] {
        inserted += client
            .execute_prepared(&insert, task)
            .await?
            .ok_or("INSERT did not report a row count")?;
    }
    println!("Inserted {inserted} tasks");

    let by_status = client
        .prepare::<(Bool,)>("SELECT id, title FROM example_tasks WHERE done = $1 ORDER BY id")
        .await?;
    let mut pending = client
        .query_prepared(&by_status, (false,))
        .decode_with(|row| {
            let title: &str = row.try_get(1)?;
            Ok(Task {
                id: row.try_get(0)?,
                title: title.to_owned(),
            })
        })
        .submit()
        .await?;

    while let Some(task) = pending.next().await {
        println!("{:?}", task?);
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    smol::block_on(run())
}
