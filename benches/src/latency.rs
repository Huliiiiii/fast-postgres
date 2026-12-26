use std::io::{self, Write};
use std::time::{Duration, Instant};

use tokio::runtime::Builder;

use crate::database::Database;

pub(super) const WARMUP_QUERIES: usize = 128;

pub(super) struct ClientCpu {
    user: Duration,
    system: Duration,
}

impl ClientCpu {
    #[cfg(unix)]
    pub(super) fn now() -> Self {
        let mut usage = std::mem::MaybeUninit::uninit();
        // SAFETY: getrusage writes to a valid rusage buffer and initializes it on success.
        if unsafe { libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) } != 0 {
            panic!("getrusage failed: {}", io::Error::last_os_error());
        }
        // SAFETY: getrusage succeeded.
        let usage = unsafe { usage.assume_init() };
        let duration = |t: libc::timeval| Duration::new(t.tv_sec as u64, t.tv_usec as u32 * 1000);
        Self {
            user: duration(usage.ru_utime),
            system: duration(usage.ru_stime),
        }
    }

    #[cfg(windows)]
    pub(super) fn now() -> Self {
        use winapi::shared::minwindef::FILETIME;
        use winapi::um::processthreadsapi::{GetCurrentProcess, GetProcessTimes};

        let [mut created, mut exited, mut system, mut user] = [FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        }; 4];
        // SAFETY: The current process handle is valid and each output has its own storage.
        let ok = unsafe {
            GetProcessTimes(
                GetCurrentProcess(),
                &mut created,
                &mut exited,
                &mut system,
                &mut user,
            )
        };
        if ok == 0 {
            panic!("GetProcessTimes failed: {}", io::Error::last_os_error());
        }
        let duration = |t: FILETIME| {
            let ticks = (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
            Duration::from_nanos(ticks * 100)
        };
        Self {
            user: duration(user),
            system: duration(system),
        }
    }

    pub(super) fn elapsed(self) -> Self {
        let end = Self::now();
        Self {
            user: end.user - self.user,
            system: end.system - self.system,
        }
    }
}

pub(super) struct Timings {
    pub(super) latencies: Vec<Duration>,
    pub(super) client_cpu: ClientCpu,
}

pub(super) enum Action {
    List,
    Sample {
        name: String,
        count: usize,
        timings: Option<Timings>,
    },
}

impl Action {
    pub(super) fn write_samples(self) {
        if let Self::Sample { name, timings, .. } = self {
            let timings = timings.unwrap_or_else(|| panic!("unknown benchmark case {name}"));
            let mut stdout = io::BufWriter::new(io::stdout().lock());
            writeln!(stdout, "{name}").unwrap();
            writeln!(stdout, "{}", timings.client_cpu.user.as_nanos()).unwrap();
            writeln!(stdout, "{}", timings.client_cpu.system.as_nanos()).unwrap();
            for time in timings.latencies {
                writeln!(stdout, "{}", time.as_nanos()).unwrap();
            }
            stdout.flush().unwrap();
        }
    }
}

pub(super) struct Workload<'a> {
    pub(super) name: &'static str,
    pub(super) rows: &'static [i32],
    pub(super) action: &'a mut Action,
}

impl Workload<'_> {
    pub(super) fn async_case<F>(
        &mut self,
        database: &Database,
        driver: &str,
        run: impl FnOnce(Database, i32, usize) -> F,
    ) where
        F: Future<Output = Timings> + Send + 'static,
    {
        self.case(driver, |row_count, count| {
            let runtime = Builder::new_multi_thread()
                .worker_threads(8)
                .enable_all()
                .build()
                .unwrap();
            let task = runtime.spawn(run(database.clone(), row_count, count));
            runtime.block_on(task).unwrap()
        });
    }

    pub(super) fn case(&mut self, driver: &str, run: impl FnOnce(i32, usize) -> Timings) {
        for &rows in self.rows {
            let case = format!("{}/{driver}/{rows}", self.name);
            match self.action {
                Action::List => println!("{case}"),
                Action::Sample {
                    name,
                    count,
                    timings,
                } => {
                    if *name == case {
                        assert!(timings.is_none(), "duplicate benchmark case {case}");
                        *timings = Some(run(rows, *count));
                        return;
                    }
                }
            }
        }
    }
}

pub(super) fn elapsed_after_query<T>(start: Instant, result: T) -> Duration {
    let rows = std::hint::black_box(result);
    let elapsed = start.elapsed();
    drop(rows);
    elapsed
}

// Expand the same loop for blocking queries and futures borrowing a connection.
macro_rules! measure_queries {
    ($count:expr, $query:expr) => {{
        use $crate::latency::{Timings, WARMUP_QUERIES, elapsed_after_query};
        let mut latencies = Vec::with_capacity($count);
        for _ in 0..WARMUP_QUERIES {
            std::hint::black_box($query);
        }

        let cpu_start = $crate::latency::ClientCpu::now();
        for _ in 0..$count {
            let start = std::time::Instant::now();
            let elapsed = elapsed_after_query(start, $query);
            latencies.push(elapsed);
        }
        Timings {
            latencies,
            client_cpu: cpu_start.elapsed(),
        }
    }};
}
pub(super) use measure_queries;
