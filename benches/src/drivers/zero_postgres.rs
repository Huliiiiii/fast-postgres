use zero_postgres::conversion::{FromRow, FromWireValue};
use zero_postgres::protocol::backend::query::{DataRow, FieldDescription};
#[cfg(feature = "diesel-sync")]
use zero_postgres::sync::Conn;

use crate::database::{CHECK_TRANSPORT, Database, FORCE_GENERIC_PLAN, assert_transport};
#[cfg(feature = "diesel-sync")]
use crate::harness::measure_collect_all_sync;
use crate::harness::{Workload, measure_collect_all, measure_stream};
use crate::reads::{DoubleMixedRow, ReadQuery};

// zero-postgres implements FromRow for tuples with at most twelve fields.
pub(crate) struct ZeroDoubleMixedRow(DoubleMixedRow);

impl From<ZeroDoubleMixedRow> for DoubleMixedRow {
    fn from(row: ZeroDoubleMixedRow) -> Self {
        row.0
    }
}

macro_rules! zero_double_row {
    ($($index:tt),+) => {
        impl<'a> FromRow<'a> for ZeroDoubleMixedRow {
            fn from_row_text(columns: &[FieldDescription], row: DataRow<'a>) -> zero_postgres::Result<Self> {
                zero_double_row!(@decode from_text, columns, row, $($index),+)
            }

            fn from_row_binary(columns: &[FieldDescription], row: DataRow<'a>) -> zero_postgres::Result<Self> {
                zero_double_row!(@decode from_binary, columns, row, $($index),+)
            }
        }
    };
    (@decode $method:ident, $columns:ident, $row:ident, $($index:tt),+) => {{
        let columns = $columns.first_chunk::<18>()
            .ok_or_else(|| zero_postgres::Error::Decode("expected 18 columns".into()))?;
        let mut fields = $row.iter();
        Ok(Self(($(match fields.next().flatten() {
            Some(bytes) => FromWireValue::$method(columns[$index].type_oid(), bytes)?,
            None => FromWireValue::from_null()?,
        },)+)))
    }};
}

zero_double_row!(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17);

fn options(database: &Database) -> zero_postgres::Opts {
    zero_postgres::Opts {
        // zero-postgres combines this field with the port to form a socket address.
        host: if database.host.contains(':') {
            format!("[{}]", database.host)
        } else {
            database.host.clone()
        },
        socket: database.socket_path().map(str::to_owned),
        port: database.port,
        user: database.user.clone(),
        database: Some(database.name.clone()),
        password: database.password.clone(),
        upgrade_to_unix_socket: false,
        client_timeout: zero_postgres::ClientTimeout {
            query: None,
            ..Default::default()
        },
        ..Default::default()
    }
}

async fn prepare<Q: ReadQuery>(
    database: &Database,
) -> (zero_postgres::tokio::Conn, zero_postgres::PreparedStatement) {
    let mut client = zero_postgres::tokio::Conn::new(options(database))
        .await
        .unwrap();
    let (unix_socket,) = client.query_first(CHECK_TRANSPORT).await.unwrap().unwrap();
    assert_transport(database, "zero-postgres", unix_socket);
    client.query_drop(FORCE_GENERIC_PLAN).await.unwrap();
    let statement = client.prepare(Q::SQL).await.unwrap();
    (client, statement)
}

pub(super) fn benchmark_async<Q: ReadQuery>(workload: &mut Workload<'_>, database: &Database) {
    workload.async_case(
        database,
        "stream/zero-postgres",
        |database, row_count, count| async move {
            let (mut client, statement) = prepare::<Q>(&database).await;
            measure_stream!(Q, count, row_count, async |parameter, consume| {
                client
                    .exec_foreach(
                        &statement,
                        (parameter[0], parameter[1]),
                        |row: Q::ZeroRow| {
                            consume(row.into());
                            Ok(())
                        },
                    )
                    .await
                    .unwrap();
            })
        },
    );
    workload.async_case(
        database,
        "collect/zero-postgres",
        |database, row_count, count| async move {
            let (mut client, statement) = prepare::<Q>(&database).await;
            measure_collect_all!(
                Q,
                count,
                row_count,
                async |parameter| {
                    client
                        .exec_collect(&statement, (parameter[0], parameter[1]))
                        .await
                        .unwrap()
                },
                Q::ZeroRow
            )
        },
    );
}

#[cfg(feature = "diesel-sync")]
fn connect_sync(database: &Database) -> Conn {
    let mut client = Conn::new(options(database)).unwrap();
    let (unix_socket,) = client
        .query_first(CHECK_TRANSPORT)
        .unwrap()
        .expect("the transport check returns a value");
    assert_transport(database, "zero-postgres-sync", unix_socket);
    client.query_drop(FORCE_GENERIC_PLAN).unwrap();
    client
}

#[cfg(feature = "diesel-sync")]
pub(super) fn benchmark_sync<Q: ReadQuery>(workload: &mut Workload<'_>, database: &Database) {
    let prepare = || {
        let mut client = connect_sync(database);
        let statement = client.prepare(Q::SQL).unwrap();
        (client, statement)
    };
    workload.case("stream/zero-postgres-sync", |row_count, count| {
        let (mut client, statement) = prepare();
        measure_stream!(Q, count, row_count, |parameter, consume| {
            client
                .exec_foreach(
                    &statement,
                    (parameter[0], parameter[1]),
                    |row: Q::ZeroRow| {
                        consume(row.into());
                        Ok(())
                    },
                )
                .unwrap();
        })
    });
    workload.case("collect/zero-postgres-sync", |row_count, count| {
        let (mut client, statement) = prepare();
        measure_collect_all_sync::<Q, Q::ZeroRow>(count, row_count, |parameter| {
            client
                .exec_collect(&statement, (parameter[0], parameter[1]))
                .unwrap()
        })
    });
}
