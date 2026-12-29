#[cfg(any(feature = "diesel-async", feature = "diesel-sync"))]
pub(crate) mod diesel;
mod fast_postgres;
#[cfg(feature = "diesel-sync")]
pub(crate) mod libpq;
mod sqlx;
mod tokio_postgres;
mod xitca_postgres;
pub(crate) mod zero_postgres;

use crate::database::Database;
use crate::harness::Workload;
use crate::reads::ReadQuery;

pub(super) fn benchmark_async<Q: ReadQuery>(workload: &mut Workload<'_>, database: &Database) {
    fast_postgres::benchmark_async::<Q>(workload, database);
    tokio_postgres::benchmark_async::<Q>(workload, database);
    xitca_postgres::benchmark_async::<Q>(workload, database);
    zero_postgres::benchmark_async::<Q>(workload, database);
    sqlx::benchmark_async::<Q>(workload, database);
    #[cfg(feature = "diesel-async")]
    diesel::benchmark_async::<Q>(workload, database);
}

#[cfg(feature = "diesel-sync")]
pub(super) fn benchmark_sync<Q: ReadQuery>(workload: &mut Workload<'_>, database: &Database) {
    fast_postgres::benchmark_sync::<Q>(workload, database);
    zero_postgres::benchmark_sync::<Q>(workload, database);
    tokio_postgres::benchmark_sync::<Q>(workload, database);
    xitca_postgres::benchmark_sync::<Q>(workload, database);
    diesel::benchmark_sync::<Q>(workload, database);
    libpq::benchmark_sync::<Q>(workload, database);
}
