#[cfg(feature = "count-allocations")]
mod allocations;
mod database;
mod drivers;
mod fixtures;
mod harness;
#[cfg(not(feature = "count-allocations"))]
mod latency;
mod reads;

use std::env;
use std::num::NonZeroUsize;

use tokio::runtime::Builder;

use database::Database;
use harness::Action;
use reads::{DoubleMixedRows, MixedRows, ReadQuery, WideText};

#[cfg(not(feature = "count-allocations"))]
#[global_allocator]
static GLOBAL_ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn benchmark_workload<Q: ReadQuery>(
    action: &mut Action,
    database: &Database,
    suite: &str,
) -> database::BenchResult<()> {
    let mut workload = action.workload(Q::NAME, Q::ROW_COUNTS);
    match suite {
        "queries" => drivers::benchmark_async::<Q>(&mut workload, database),
        #[cfg(feature = "diesel-sync")]
        "sync" => drivers::benchmark_sync::<Q>(&mut workload, database),
        _ => return Err(format!("unavailable benchmark suite {suite}").into()),
    }
    Ok(())
}

fn main() -> database::BenchResult<()> {
    const USAGE: &str = "run benchmarks with `cargo x bench`";
    let database = Database::from_env()?;
    let args: Vec<_> = env::args().skip(1).collect();
    let (suite, mut action) = match args.as_slice() {
        [command] if command == "prepare" => {
            return Builder::new_current_thread()
                .enable_all()
                .build()?
                .block_on(async {
                    let mut client = database.connect_tokio().await?;
                    database::verify_local_server(&client).await?;
                    fixtures::prepare(&mut client).await?;
                    database::print_server_settings(&client).await;
                    Ok(())
                });
        }
        [command, suite] if command == "list" => (suite, Action::List),
        [command, suite, name, count] if command == "sample" => {
            #[cfg(not(feature = "count-allocations"))]
            latency::instructions::prepare();
            (
                suite,
                Action::Sample {
                    name: name.clone(),
                    count: count.parse::<NonZeroUsize>()?.get(),
                    result: None,
                },
            )
        }
        _ => return Err(USAGE.into()),
    };

    benchmark_workload::<MixedRows>(&mut action, &database, suite)?;
    benchmark_workload::<DoubleMixedRows>(&mut action, &database, suite)?;
    benchmark_workload::<WideText>(&mut action, &database, suite)?;
    action.write_samples();
    Ok(())
}
