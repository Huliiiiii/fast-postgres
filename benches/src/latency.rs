use std::env;
use std::future::Future;
#[cfg(feature = "diesel-sync")]
use std::hint::black_box;
use std::io::{self, Write};
use std::num::NonZeroUsize;
use std::time::Duration;

use criterion::Bencher;
use tokio::runtime::Runtime;
use tokio::sync::{mpsc, oneshot};

// Queries per connection before latency sampling.
pub(super) const WARMUP_QUERIES: usize = 128;

fn sample_count() -> Option<usize> {
    env::var("FAST_POSTGRES_BENCH_LATENCY_SAMPLES")
        .ok()
        .map(|samples| {
            samples
                .parse::<NonZeroUsize>()
                .expect("FAST_POSTGRES_BENCH_LATENCY_SAMPLES must be a positive integer")
                .get()
        })
}

fn raw_samples() -> bool {
    env::var_os("FAST_POSTGRES_BENCH_RAW_SAMPLES").is_some()
}

pub(super) fn check_mode() {
    if sample_count().is_some() {
        assert!(
            env::args_os().any(|arg| arg == "--test"),
            "latency sampling requires --test; run Criterion without latency sampling"
        );
    }
}

pub(super) struct Samples {
    name: String,
    pub(super) count: usize,
    raw: bool,
    pub(super) timings: Vec<Duration>,
}

impl Samples {
    fn new(workload: &str, client: &str, row_count: i32) -> Option<Self> {
        let count = sample_count()?;
        Some(Self {
            name: format!("{workload}/{client}/{row_count}"),
            count,
            raw: raw_samples(),
            timings: Vec::with_capacity(count),
        })
    }

    fn write_samples(&self, timings: &[Duration]) {
        let mut stdout = io::BufWriter::new(io::stdout().lock());
        for time in timings {
            let nanos = time.as_nanos();
            writeln!(stdout, "query_sample,{},{nanos},0,{nanos}", self.name).unwrap();
        }
        stdout.flush().unwrap();
    }

    pub(super) fn finish(self) {
        // Keep the samples in execution order until after export.
        if self.raw {
            self.write_samples(&self.timings);
        }
        let Self {
            name, mut timings, ..
        } = self;
        let count = timings.len();
        let mean =
            timings.iter().map(Duration::as_secs_f64).sum::<f64>() * 1_000_000.0 / count as f64;
        timings.sort_unstable();
        let best = timings[0].as_secs_f64() * 1_000_000.0;
        let p50 = timings[count - count / 2 - 1].as_secs_f64() * 1_000_000.0;
        let p95 = timings[count - count / 20 - 1].as_secs_f64() * 1_000_000.0;
        let p99 = timings[count - count / 100 - 1].as_secs_f64() * 1_000_000.0;
        println!(
            "{name}: best={best:.3} us mean={mean:.3} us p50={p50:.3} us p95={p95:.3} us p99={p99:.3} us n={count}"
        );
    }
}

pub(super) type IterationBatch = (u64, oneshot::Sender<Duration>);

pub(super) struct AsyncBatches {
    pub(super) samples: Option<Samples>,
    pub(super) iterations: mpsc::UnboundedReceiver<IterationBatch>,
}

// Expand the loop at the call site so the compiler can check that the query
// future is Send even when it borrows the connection.
macro_rules! record_async_samples {
    ($batches:expr, $sample:expr) => {
        if let Some(mut samples) = $batches.samples.take() {
            for _ in 0..$crate::latency::WARMUP_QUERIES {
                std::hint::black_box($sample);
            }
            for _ in 0..samples.count {
                samples.timings.push($sample);
            }
            samples.finish();
            return;
        }
    };
}
pub(super) use record_async_samples;

pub(super) fn benchmark_async<F>(
    bencher: &mut Bencher<'_>,
    runtime: &Runtime,
    workload: &str,
    client: &str,
    row_count: i32,
    measure: impl FnOnce(AsyncBatches) -> F,
) where
    F: Future<Output = ()> + Send + 'static,
{
    let samples = Samples::new(workload, client, row_count);
    let record_latency = samples.is_some();
    let (requests, iterations) = mpsc::unbounded_channel();
    let task = runtime.spawn(measure(AsyncBatches {
        samples,
        iterations,
    }));
    if record_latency {
        runtime.block_on(task).unwrap();
        bencher.iter_custom(|_| Duration::ZERO);
    } else {
        bencher.iter_custom(|count| {
            let (result, elapsed) = oneshot::channel();
            requests.send((count, result)).unwrap();
            elapsed.blocking_recv().unwrap()
        });
        drop(requests);
        runtime.block_on(task).unwrap();
    }
}

#[cfg(feature = "diesel-sync")]
pub(super) fn run_sync(
    workload: &str,
    client: &str,
    row_count: i32,
    mut sample: impl FnMut() -> Duration,
) -> bool {
    let Some(mut samples) = Samples::new(workload, client, row_count) else {
        return false;
    };

    for _ in 0..WARMUP_QUERIES {
        black_box(sample());
    }
    for _ in 0..samples.count {
        samples.timings.push(sample());
    }
    samples.finish();
    true
}
