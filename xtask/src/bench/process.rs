use std::env;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, ensure};
use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tokio::time::timeout;

pub(super) struct Measurement {
    pub(super) driver: String,
    pub(super) started_unix_ns: u128,
    pub(super) samples: Vec<u64>,
}

pub(super) fn unix_time_ns() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the system clock should be after the Unix epoch")
        .as_nanos()
}

pub(super) async fn capture(
    mut command: Command,
    limit: Duration,
    operation: &str,
) -> Result<String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .kill_on_drop(true)
        .spawn()
        .with_context(|| format!("could not start {operation}"))?;
    let mut stdout = child
        .stdout
        .take()
        .expect("the child should have piped stdout");
    let mut output = Vec::new();
    let status = timeout(limit, async {
        stdout.read_to_end(&mut output).await?;
        child.wait().await
    })
    .await
    .with_context(|| format!("{operation} timed out after {limit:?}"))
    .and_then(|status| status.with_context(|| format!("{operation} failed")));

    let status = match status {
        Ok(status) => status,
        Err(error) => {
            return match child.kill().await {
                Ok(()) => Err(error),
                Err(cleanup) => {
                    Err(error.context(format!("could not stop {operation}: {cleanup}")))
                }
            };
        }
    };
    ensure!(
        status.success(),
        "{operation} exited with {status}\n{}",
        String::from_utf8_lossy(&output)
    );
    String::from_utf8(output).with_context(|| format!("{operation} emitted non-UTF-8 stdout"))
}

pub(super) fn harness_command(binary: &Path, env: &[(&str, String)]) -> Command {
    let mut command = Command::new(binary);
    for (name, _) in env::vars_os() {
        if name.as_encoded_bytes().starts_with(b"FAST_POSTGRES_BENCH_") {
            command.env_remove(name);
        }
    }
    command.env_remove("PGHOSTADDR");
    command.envs(env.iter().map(|(name, value)| (*name, value)));
    command
}

fn sample_command(binary: &Path, env: &[(&str, String)], name: &str, count: usize) -> Command {
    let mut command = harness_command(binary, env);
    command
        .arg(format!(r"\A{}\z", regex::escape(name)))
        .arg("--test")
        .env("FAST_POSTGRES_BENCH_LATENCY_SAMPLES", count.to_string())
        .env("FAST_POSTGRES_BENCH_RAW_SAMPLES", "1");
    command
}

fn sample_elapsed(line: &str, name: &str) -> Result<u64> {
    let mut fields = line.split(',');
    let case = fields.nth(1).context("missing case in query sample")?;
    ensure!(case == name, "received samples for {case}, expected {name}");
    let elapsed = fields.nth(2).context("missing duration in query sample")?;
    ensure!(
        fields.next().is_none(),
        "extra fields in query sample for {name}"
    );
    elapsed
        .parse()
        .with_context(|| format!("invalid sample duration for {name}: {elapsed:?}"))
}

fn query_samples(stdout: &str, name: &str, count: usize) -> Result<Vec<u64>> {
    ensure!(
        stdout.lines().filter(|line| *line == "Success").count() == 1,
        "expected one successful case for {name}\n{stdout}"
    );
    let samples = stdout
        .lines()
        .filter(|line| line.starts_with("query_sample,"))
        .map(|line| sample_elapsed(line, name))
        .collect::<Result<Vec<_>>>()?;
    ensure!(
        samples.len() == count,
        "expected {count} samples for {name}, got {}",
        samples.len()
    );
    Ok(samples)
}

pub(super) async fn measure_round(
    binary: &Path,
    env: &[(&str, String)],
    names: &[(String, String)],
    sample_count: usize,
    limit: Duration,
) -> Result<Vec<Measurement>> {
    ensure!(sample_count > 0, "benchmark sample count must be positive");

    let mut measurements = Vec::with_capacity(names.len());
    for (driver, name) in names {
        let started_unix_ns = unix_time_ns();
        let stdout = capture(
            sample_command(binary, env, name, sample_count),
            limit,
            &format!("benchmark {name}"),
        )
        .await?;
        measurements.push(Measurement {
            driver: driver.clone(),
            started_unix_ns,
            samples: query_samples(&stdout, name, sample_count)?,
        });
    }
    Ok(measurements)
}
