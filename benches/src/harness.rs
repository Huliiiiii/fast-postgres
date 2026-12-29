use std::io::{self, Write};

use tokio::runtime::Builder;

#[cfg(feature = "count-allocations")]
pub(crate) use crate::allocations::Allocations as Measurement;
use crate::database::Database;
#[cfg(not(feature = "count-allocations"))]
pub(crate) use crate::latency::Timings as Measurement;
use crate::reads::ReadQuery;

pub(super) const WARMUP_QUERIES: usize = 128;

pub(super) enum Action {
    List,
    Sample {
        name: String,
        count: usize,
        result: Option<Measurement>,
    },
}

impl Action {
    pub(super) fn workload(&mut self, name: &'static str, rows: &'static [i32]) -> Workload<'_> {
        Workload {
            name,
            rows,
            action: self,
        }
    }

    pub(super) fn write_samples(self) {
        let Self::Sample { name, result, .. } = self else {
            return;
        };
        let result = result.unwrap_or_else(|| panic!("unknown benchmark case {name}"));
        let mut stdout = io::BufWriter::new(io::stdout().lock());
        #[cfg(not(feature = "count-allocations"))]
        {
            writeln!(stdout, "{name}").unwrap();
            writeln!(stdout, "{}", result.client_user_cpu.as_nanos()).unwrap();
            writeln!(stdout, "{}", result.client_system_cpu.as_nanos()).unwrap();
            match result.client_instructions {
                Some(count) => writeln!(stdout, "{count}").unwrap(),
                None => writeln!(stdout, "unavailable").unwrap(),
            }
            for time in result.latencies {
                writeln!(stdout, "{}", time.as_nanos()).unwrap();
            }
        }
        #[cfg(feature = "count-allocations")]
        writeln!(stdout, "{} {}", result.requests, result.requested_bytes).unwrap();
        stdout.flush().unwrap();
    }
}

pub(super) struct Workload<'a> {
    name: &'static str,
    rows: &'static [i32],
    action: &'a mut Action,
}

impl Workload<'_> {
    pub(super) fn async_case<F>(
        &mut self,
        database: &Database,
        mode_and_driver: &str,
        run: impl FnOnce(Database, i32, usize) -> F,
    ) where
        F: Future<Output = Measurement> + Send + 'static,
    {
        self.case(mode_and_driver, |row_count, count| {
            let runtime = Builder::new_multi_thread()
                .worker_threads(8)
                .enable_all()
                .build()
                .unwrap();
            let task = runtime.spawn(run(database.clone(), row_count, count));
            runtime.block_on(task).unwrap()
        });
    }

    pub(super) fn case(
        &mut self,
        mode_and_driver: &str,
        run: impl FnOnce(i32, usize) -> Measurement,
    ) {
        for &rows in self.rows {
            let case = format!("{}/{mode_and_driver}/{rows}", self.name);
            match self.action {
                Action::List => println!("{case}"),
                Action::Sample {
                    name,
                    count,
                    result,
                } => {
                    if *name == case {
                        assert!(result.is_none(), "duplicate benchmark case {case}");
                        *result = Some(run(rows, *count));
                        return;
                    }
                }
            }
        }
    }
}

// Expand the same loop for blocking queries and futures borrowing a connection.
macro_rules! measure_queries {
    ($count:expr, $rows:expr, |$window:ident| $query:expr) => {{
        use $crate::harness::{Measurement, WARMUP_QUERIES};
        let windows = $crate::fixtures::windows($rows, WARMUP_QUERIES + $count);
        let (warmup, samples) = windows.split_at(WARMUP_QUERIES);
        for &$window in warmup {
            std::hint::black_box($query);
        }

        #[cfg(feature = "count-allocations")]
        {
            let start = Measurement::snapshot();
            for &$window in samples {
                std::hint::black_box($query);
            }
            start.since_start()
        }
        #[cfg(not(feature = "count-allocations"))]
        {
            use $crate::latency::{client_cpu_time, elapsed_after_query, instructions};
            let mut latencies = Vec::with_capacity($count);
            instructions::start();
            let (user_start, system_start) = client_cpu_time();
            for &$window in samples {
                let start = std::time::Instant::now();
                let elapsed = elapsed_after_query(start, $query);
                latencies.push(elapsed);
            }
            let (user_end, system_end) = client_cpu_time();
            Measurement {
                latencies,
                client_user_cpu: user_end - user_start,
                client_system_cpu: system_end - system_start,
                client_instructions: instructions::finish(),
            }
        }
    }};
}
pub(super) use measure_queries;

// Expand the consumer at the call site so timed streams have no validation branch.
macro_rules! check_stream {
    ($query_type:ty, $row_count:expr, |$parameter:ident, $consume:ident| $stream:block) => {{
        let $parameter = $crate::fixtures::windows($row_count, 1)[0];
        let mut position = 0;
        {
            let $consume = &mut |row: <$query_type as $crate::reads::ReadQuery>::Row| {
                position += 1;
                <$query_type>::check_row(row, $parameter[0] + position - 1);
            };
            $stream
        }
        assert_eq!(position, $row_count, "streamed row count");
    }};
}
pub(super) use check_stream;

macro_rules! measure_stream {
    ($query_type:ty, $count:ident, $row_count:ident,
     async |$parameter:ident, $consume:ident| $stream:block) => {{
        $crate::harness::check_stream!($query_type, $row_count, |$parameter, $consume| $stream);
        let query = &mut async |$parameter: [i32; 2]| {
            let $consume = &mut |row: <$query_type as $crate::reads::ReadQuery>::Row| {
                std::hint::black_box(row);
            };
            $stream
        };
        $crate::harness::measure_queries!($count, $row_count, |window| query(std::hint::black_box(
            window
        ))
        .await)
    }};
    ($query_type:ty, $count:expr, $row_count:expr,
     |$parameter:ident, $consume:ident| $stream:block) => {{
        $crate::harness::check_stream!($query_type, $row_count, |$parameter, $consume| $stream);
        let query = &mut |$parameter: [i32; 2]| {
            let $consume = &mut |row: <$query_type as $crate::reads::ReadQuery>::Row| {
                std::hint::black_box(row);
            };
            $stream
        };
        $crate::harness::measure_queries!($count, $row_count, |window| query(std::hint::black_box(
            window
        )))
    }};
}
pub(super) use measure_stream;

macro_rules! measure_collect_all {
    ($query_type:ty, $count:ident, $row_count:ident, async |$parameter:ident| $collect:block $(, $row:ty)?) => {{
        let query = &mut async |$parameter: [i32; 2]| -> Vec<$crate::harness::measure_collect_all!(@row $query_type $(, $row)?)> { $collect };
        let window = $crate::fixtures::windows($row_count, 1)[0];
        $crate::harness::check_collection::<$query_type>(window, query(window).await);
        $crate::harness::measure_queries!($count, $row_count, |window| query(std::hint::black_box(window)).await)
    }};
    (@row $query_type:ty) => { <$query_type as $crate::reads::ReadQuery>::Row };
    (@row $query_type:ty, $row:ty) => { $row };
}
pub(super) use measure_collect_all;

#[cfg(feature = "diesel-sync")]
pub(super) fn measure_collect_all_sync<Q: ReadQuery, R: Into<Q::Row>>(
    count: usize,
    row_count: i32,
    mut query: impl FnMut([i32; 2]) -> Vec<R>,
) -> Measurement {
    let window = crate::fixtures::windows(row_count, 1)[0];
    check_collection::<Q>(window, query(window));
    crate::harness::measure_queries!(count, row_count, |window| query(std::hint::black_box(
        window
    )))
}

pub(super) fn check_collection<Q: ReadQuery>([start, end]: [i32; 2], rows: Vec<impl Into<Q::Row>>) {
    assert_eq!(
        rows.len(),
        (end - start + 1) as usize,
        "{} row count",
        Q::NAME
    );
    for (position, row) in (start..=end).zip(rows) {
        Q::check_row(row.into(), position);
    }
}
