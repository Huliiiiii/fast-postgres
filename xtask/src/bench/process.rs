use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, ensure};
use tokio::process::Command;
use tokio::time::timeout;

use super::Args;

pub(super) fn unix_time_ns() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the system clock should be after the Unix epoch")
        .as_nanos()
}

pub(super) async fn capture(command: &mut Command, operation: &str) -> Result<String> {
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .with_context(|| format!("could not start {operation}"))?;
    let limit = Duration::from_secs(300);
    let output = timeout(limit, child.wait_with_output())
        .await
        .with_context(|| format!("{operation} timed out after {limit:?}"))?
        .with_context(|| format!("{operation} failed"))?;
    ensure!(
        output.status.success(),
        "{operation} exited with {}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stdout)
    );
    String::from_utf8(output.stdout)
        .with_context(|| format!("{operation} emitted non-UTF-8 stdout"))
}

pub(super) struct Measurement {
    pub(super) started_unix_ns: u128,
    pub(super) client_user_cpu_ns: u64,
    pub(super) client_system_cpu_ns: u64,
    pub(super) client_instructions: Option<u64>,
    pub(super) client_allocations: Option<u64>,
    pub(super) client_requested_bytes: Option<u64>,
    pub(super) samples: Vec<u64>,
}

impl Args {
    pub(super) fn harness_command(&self, binary: &Path) -> Command {
        let mut command = Command::new(binary);
        command
            .env_remove("FAST_POSTGRES_BENCH_LOCAL_CPU")
            .env_remove("FAST_POSTGRES_BENCH_SOCKET")
            .env_remove("PGHOSTADDR");
        if let Some(url) = &self.url {
            command.env("FAST_POSTGRES_BENCH_URL", url);
        }
        if let Some(socket) = &self.socket {
            command.env("FAST_POSTGRES_BENCH_SOCKET", socket);
        }
        command
    }

    pub(super) async fn measure(
        &self,
        binary: &Path,
        allocation_binary: Option<&Path>,
        name: &str,
    ) -> Result<Measurement> {
        let count = self.samples.get();
        let command = |binary: &Path| {
            let mut command = self.harness_command(binary);
            command
                .args(["sample", self.suite.name(), name])
                .arg(count.to_string());
            command
        };

        let started_unix_ns = unix_time_ns();
        let stdout = capture(&mut command(binary), &format!("benchmark {name}")).await?;
        let (client_user_cpu_ns, client_system_cpu_ns, client_instructions, samples) =
            parse_timings(&stdout, name, count)?;

        let (client_allocations, client_requested_bytes) = if let Some(binary) = allocation_binary {
            let stdout = capture(
                &mut command(binary),
                &format!("count allocations for {name}"),
            )
            .await?;
            let (allocations, bytes) = stdout
                .trim_end()
                .split_once(' ')
                .with_context(|| format!("missing allocation counts for {name}"))?;
            (
                Some(
                    allocations
                        .parse()
                        .with_context(|| format!("invalid allocation count for {name}"))?,
                ),
                Some(
                    bytes
                        .parse()
                        .with_context(|| format!("invalid requested byte count for {name}"))?,
                ),
            )
        } else {
            (None, None)
        };
        Ok(Measurement {
            started_unix_ns,
            client_user_cpu_ns,
            client_system_cpu_ns,
            client_instructions,
            client_allocations,
            client_requested_bytes,
            samples,
        })
    }
}

fn parse_timings(
    stdout: &str,
    name: &str,
    count: usize,
) -> Result<(u64, u64, Option<u64>, Vec<u64>)> {
    let mut lines = stdout.lines();
    ensure!(lines.next() == Some(name), "expected samples for {name}");
    let mut cpu_time = |mode: &str| {
        lines
            .next()
            .with_context(|| format!("missing client {mode} CPU time for {name}"))?
            .parse()
            .with_context(|| format!("invalid client {mode} CPU time for {name}"))
    };
    let user = cpu_time("user")?;
    let system = cpu_time("system")?;
    let instructions = match lines
        .next()
        .with_context(|| format!("missing instruction count for {name}"))?
    {
        "unavailable" => None,
        value => Some(
            value
                .parse()
                .with_context(|| format!("invalid instruction count for {name}"))?,
        ),
    };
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
    Ok((user, system, instructions, samples))
}
