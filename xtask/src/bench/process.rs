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
    pub(super) client_user_cpu_ns: u64,
    pub(super) client_system_cpu_ns: u64,
    pub(super) samples: Vec<u64>,
}

pub(super) fn unix_time_ns() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the system clock should be after the Unix epoch")
        .as_nanos()
}

pub(super) async fn capture(mut command: Command, operation: &str) -> Result<String> {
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
    let limit = Duration::from_secs(300);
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

fn parse_timings(stdout: &str, name: &str, count: usize) -> Result<(u64, u64, Vec<u64>)> {
    let mut lines = stdout.lines();
    ensure!(lines.next() == Some(name), "expected samples for {name}");
    let mut cpu_time = |mode: &str| -> Result<u64> {
        lines
            .next()
            .with_context(|| format!("missing client {mode} CPU time for {name}"))?
            .parse()
            .with_context(|| format!("invalid client {mode} CPU time for {name}"))
    };
    let user = cpu_time("user")?;
    let system = cpu_time("system")?;
    let samples = lines
        .map(|elapsed| {
            elapsed
                .parse()
                .with_context(|| format!("invalid sample duration for {name}: {elapsed:?}"))
        })
        .collect::<Result<Vec<_>>>()?;
    ensure!(
        samples.len() == count,
        "expected {count} samples for {name}, got {}",
        samples.len()
    );
    Ok((user, system, samples))
}

pub(super) async fn measure_round(
    binary: &Path,
    env: &[(&str, String)],
    suite: &str,
    names: &[(String, String)],
    sample_count: usize,
) -> Result<Vec<Measurement>> {
    let mut measurements = Vec::with_capacity(names.len());
    for (driver, name) in names {
        let started_unix_ns = unix_time_ns();
        let mut command = harness_command(binary, env);
        command
            .args(["sample", suite, name])
            .arg(sample_count.to_string());
        let stdout = capture(command, &format!("benchmark {name}")).await?;
        let (client_user_cpu_ns, client_system_cpu_ns, samples) =
            parse_timings(&stdout, name, sample_count)?;
        measurements.push(Measurement {
            driver: driver.clone(),
            started_unix_ns,
            client_user_cpu_ns,
            client_system_cpu_ns,
            samples,
        });
    }
    Ok(measurements)
}
