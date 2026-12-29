mod local;
mod process;

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use clap::ValueEnum;
use process::{capture, unix_time_ns};
use rand::{SeedableRng, rngs::StdRng, seq::SliceRandom};
use regex::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::process::Command;

#[derive(Clone, Copy, ValueEnum)]
enum Suite {
    /// Async clients on Tokio.
    Queries,
    /// Blocking clients. Requires the libpq development package.
    Sync,
}

impl Suite {
    fn name(self) -> &'static str {
        match self {
            Self::Queries => "queries",
            Self::Sync => "sync",
        }
    }
}

#[derive(clap::Args)]
pub(super) struct Args {
    /// Benchmark suite.
    #[arg(value_enum, default_value = "queries")]
    suite: Suite,
    /// PostgreSQL connection URL. Overrides FAST_POSTGRES_BENCH_URL.
    ///
    /// Without --url, --socket, or FAST_POSTGRES_BENCH_URL, starts or reuses the
    /// local benchmark cluster. With --socket, the default URL is
    /// postgresql:///postgres. Omit query strings and fragments.
    #[arg(long)]
    url: Option<OsString>,
    /// Absolute path to a Unix socket file, such as /run/postgresql/.s.PGSQL.5432.
    /// Omit the host and port from the connection URL.
    #[arg(long)]
    socket: Option<String>,
    /// Use the local benchmark cluster's Unix socket instead of TCP.
    #[arg(long, conflicts_with_all = ["url", "socket"])]
    unix: bool,
    /// Match the full workload/rows or workload/mode/rows name. Repeat to include more cases.
    ///
    /// Use mixed_rows/1 for both modes or mixed_rows/stream/1 for Stream only.
    /// Modes are stream and collect. Workloads are mixed_rows, double_mixed_rows
    /// and wide_text in both suites.
    ///
    /// Row counts are 0, 1, 10, 100, 1000 and 10000. By default, only mixed_rows
    /// includes 0 rows. Use --case '.*/0' to run all zero-row cases.
    #[arg(long, value_name = "REGEX")]
    case: Vec<String>,
    /// Select a driver by name. Repeat to compare multiple drivers.
    ///
    /// The queries suite supports fast-postgres, tokio-postgres, xitca-postgres,
    /// zero-postgres, sqlx and diesel-async.
    ///
    /// The sync suite supports fast-postgres-blocking, postgres, xitca-postgres-sync,
    /// zero-postgres-sync, diesel and libpq.
    #[arg(long)]
    driver: Vec<String>,
    /// Rounds per case. The driver order rotates between rounds.
    #[arg(long, default_value = "12")]
    rounds: NonZeroUsize,
    /// Queries per driver and round for latency, CPU time and instructions.
    /// A separate run counts allocations for the same number of queries,
    /// except for blocking Diesel and libpq.
    #[arg(long, default_value = "500")]
    samples: NonZeroUsize,
}

impl Args {
    async fn configure_connection(&mut self, root: &Path) -> Result<Option<u64>> {
        if self.url.is_some()
            || self.socket.is_some()
            || env::var_os("FAST_POSTGRES_BENCH_URL").is_some()
        {
            ensure!(
                !self.unix,
                "--unix requires FAST_POSTGRES_BENCH_URL to be unset"
            );
            return Ok(None);
        }

        local::configure(self, root).await
    }
}

fn source_files(directory: &Path, paths: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            source_files(&entry.path(), paths)?;
        } else if entry
            .path()
            .extension()
            .is_some_and(|extension| extension == "rs" || extension == "sql")
        {
            paths.push(entry.path());
        }
    }
    Ok(())
}

fn source_hash(root: &Path) -> Result<String> {
    let mut paths = [
        ".cargo/config.toml",
        "Cargo.toml",
        "Cargo.lock",
        "benches/Cargo.toml",
        "benches/Cargo.lock",
        "xtask/Cargo.toml",
        "xtask/Cargo.lock",
    ]
    .map(|path| root.join(path))
    .to_vec();
    for directory in ["src", "benches/src", "xtask/src"] {
        source_files(&root.join(directory), &mut paths)?;
    }
    paths.sort_unstable();

    let mut digest = Sha256::new();
    for path in paths {
        let relative = path
            .strip_prefix(root)
            .expect("all benchmark source files are absolute paths within the repository");
        digest.update(relative.as_os_str().as_encoded_bytes());
        digest.update(b"\0");
        digest.update(fs::read(&path).with_context(|| format!("read {}", path.display()))?);
    }
    let mut hex = String::with_capacity(64);
    for byte in digest.finalize() {
        write!(hex, "{byte:02x}").expect("writing hex digits to a String should succeed");
    }
    Ok(hex)
}

async fn build(root: &Path, features: &str) -> Result<PathBuf> {
    let mut command = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    command
        .current_dir(root)
        .args(["bench", "--manifest-path", "benches/Cargo.toml"])
        .args([
            "--locked",
            "--no-run",
            "--message-format=json",
            "--bench",
            "postgres",
        ])
        .args(["--features", features]);

    let output = capture(&mut command, "build the postgres benchmark").await?;
    for line in output.lines() {
        let message: Value = serde_json::from_str(line).context("read Cargo build output")?;
        if message["target"]["name"] == "postgres"
            && let Some(executable) = message["executable"].as_str()
        {
            return Ok(PathBuf::from(executable));
        }
    }
    bail!("Cargo did not report the postgres benchmark executable")
}

struct RunPlan<'a> {
    cases: Vec<String>,
    drivers: Vec<&'a str>,
    default_cases: Vec<String>,
    suite_drivers: BTreeSet<&'a str>,
    complete: bool,
}

fn select_cases<'a>(listing: &'a str, args: &Args, filters: &[Regex]) -> Result<RunPlan<'a>> {
    let mut cases = Vec::new();
    let mut default_cases = Vec::new();
    let mut suite_drivers = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut all_cases = BTreeSet::new();
    for line in listing.lines() {
        let fields = line.split('/').collect::<Vec<_>>();
        let [workload, mode, driver, rows] = fields[..] else {
            bail!("invalid benchmark case {line:?}");
        };
        suite_drivers.insert(driver);
        ensure!(names.insert(line), "duplicate benchmark case {line}");
        if !all_cases.insert((workload, mode, rows)) {
            continue;
        }

        let key = format!("{workload}/{mode}/{rows}");
        let short = format!("{workload}/{rows}");
        let default = !matches!(short.as_str(), "double_mixed_rows/0" | "wide_text/0");
        if default {
            default_cases.push(key.clone());
        }
        let selected = if filters.is_empty() {
            default
        } else {
            filters
                .iter()
                .any(|filter| filter.is_match(&key) || filter.is_match(&short))
        };
        if selected {
            cases.push(key);
        }
    }

    ensure!(
        !cases.is_empty(),
        "no benchmark cases matched {:?} for the {} suite",
        args.case,
        args.suite.name()
    );
    ensure!(
        names.len() == all_cases.len() * suite_drivers.len(),
        "expected every benchmark case to support all suite drivers"
    );
    let requested = args
        .driver
        .iter()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    let unavailable = requested
        .difference(&suite_drivers)
        .copied()
        .collect::<Vec<_>>();
    ensure!(
        unavailable.is_empty(),
        "driver(s) unavailable in the matching cases: {}",
        unavailable.join(", ")
    );
    let drivers = suite_drivers
        .iter()
        .copied()
        .filter(|driver| requested.is_empty() || requested.contains(driver))
        .collect::<Vec<_>>();
    let complete = drivers.len() == suite_drivers.len()
        && !default_cases.is_empty()
        && default_cases.iter().all(|key| cases.contains(key));
    Ok(RunPlan {
        cases,
        drivers,
        default_cases,
        suite_drivers,
        complete,
    })
}

fn counts_allocations(driver: &str) -> bool {
    // Rust's global allocator cannot see allocations inside libpq.
    !matches!(driver, "diesel" | "libpq")
}

#[cfg(target_os = "linux")]
fn client_cpu_affinity() -> Option<Vec<usize>> {
    let status = fs::read_to_string("/proc/thread-self/status").ok()?;
    let list = status
        .lines()
        .find_map(|line| line.strip_prefix("Cpus_allowed_list:"))?
        .trim();
    let mut cpus = Vec::new();
    for group in list.split(',') {
        if let Some((first, last)) = group.split_once('-') {
            cpus.extend(first.parse::<usize>().ok()?..=last.parse::<usize>().ok()?);
        } else {
            cpus.push(group.parse().ok()?);
        }
    }
    Some(cpus)
}

#[cfg(not(target_os = "linux"))]
fn client_cpu_affinity() -> Option<Vec<usize>> {
    None
}

async fn host_description() -> String {
    match capture(
        Command::new("uname").arg("-smr"),
        "read the client platform",
    )
    .await
    {
        Ok(output) => output.trim().to_owned(),
        Err(_) => format!("{}-{}", env::consts::ARCH, env::consts::OS),
    }
}

async fn configure_client_affinity(local: bool) -> Result<Option<Vec<usize>>> {
    if !local {
        return Ok(client_cpu_affinity());
    }

    capture(
        Command::new("taskset")
            .args(["--pid", "--cpu-list", "0-7"])
            .arg(std::process::id().to_string()),
        "pin local benchmark clients",
    )
    .await?;
    let cpus = client_cpu_affinity();
    ensure!(
        cpus.as_deref() == Some(&[0, 1, 2, 3, 4, 5, 6, 7]),
        "Local benchmark clients require CPUs 0-7"
    );
    Ok(cpus)
}

fn write_metadata(output: &Path, metadata: &Value) -> Result<()> {
    let mut json = serde_json::to_vec_pretty(metadata)?;
    json.push(b'\n');
    fs::write(output.join("metadata.json"), json)?;
    Ok(())
}

pub(super) async fn run(mut args: Args) -> Result<()> {
    let filters = args
        .case
        .iter()
        .map(|pattern| {
            Regex::new(&format!(r"\A(?:{pattern})\z"))
                .with_context(|| format!("invalid --case regex {pattern:?}"))
        })
        .collect::<Result<Vec<_>>>()?;

    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask is a subdirectory of the repository");
    let digest = source_hash(root)?;
    let suite = args.suite.name();
    let feature = match args.suite {
        Suite::Queries => "diesel-async",
        Suite::Sync => "diesel-sync",
    };
    let binary = build(root, feature).await?;
    let listing = capture(
        Command::new(&binary)
            .env_remove("FAST_POSTGRES_BENCH_URL")
            .env_remove("FAST_POSTGRES_BENCH_SOCKET")
            .args(["list", suite]),
        "list postgres benchmark cases",
    )
    .await?;
    let plan = select_cases(&listing, &args, &filters)?;
    let server_cpu = args.configure_connection(root).await?;
    let transport = if args.socket.is_some() { "unix" } else { "tcp" };
    let allocation_features = plan
        .drivers
        .iter()
        .any(|driver| counts_allocations(driver))
        .then(|| format!("{feature},count-allocations"));
    let allocation_binary = match &allocation_features {
        Some(features) => Some(build(root, features).await?),
        None => None,
    };

    let rustc = capture(
        Command::new("rustc").arg("-V"),
        "read the Rust compiler version",
    )
    .await?;
    let client_cpus = configure_client_affinity(server_cpu.is_some()).await?;
    let mut prepare = args.harness_command(&binary);
    if let Some(cpu) = server_cpu {
        prepare.env("FAST_POSTGRES_BENCH_LOCAL_CPU", cpu.to_string());
    }
    let settings = capture(
        prepare.arg("prepare"),
        "prepare the PostgreSQL benchmark database",
    )
    .await?;
    let settings = settings
        .lines()
        .map(|line| {
            line.split_once(',')
                .context("invalid PostgreSQL setting record")
        })
        .collect::<Result<BTreeMap<_, _>>>()?;

    let results = root.join("benches/results");
    let name = format!("{}-{suite}-{}", unix_time_ns(), std::process::id());
    let output = results.join(&name);
    fs::create_dir_all(&results)?;
    fs::create_dir(&output).with_context(|| format!("create {}", output.display()))?;
    println!("Results directory: {}", output.display());

    let started = unix_time_ns();
    let host = host_description().await;
    let mut metadata = json!({
        "arguments": {
            "suite": suite,
            "socket": args.socket,
            "transport": transport,
            "case": args.case,
            "driver": args.driver,
            "rounds": args.rounds.get(),
            "samples": args.samples.get(),
            "output": output,
        },
        "started_unix_ns": started,
        "host": host,
        "client_cpu_affinity": client_cpus,
        "rustc": rustc.trim(),
        "build": {
            "profile": "bench",
            "features": feature,
            "allocation_features": allocation_features,
        },
        "source_sha256": digest,
        "postgres": {transport: settings},
    });
    if let Some(cpu) = server_cpu {
        metadata["server_cpu_affinity"] = json!([cpu]);
    }
    write_metadata(&output, &metadata)?;

    measure_cases(
        &args,
        &plan,
        transport,
        &binary,
        allocation_binary.as_deref(),
        &output,
    )
    .await?;

    let defaults = plan
        .default_cases
        .iter()
        .map(|case| (case, &plan.suite_drivers))
        .collect::<BTreeMap<_, _>>();
    metadata["default_cases"] = json!(defaults);
    metadata["source_unchanged_during_run"] = json!(digest == source_hash(root)?);
    write_metadata(&output, &metadata)?;
    if plan.complete {
        let pending = output.join(".latest");
        fs::write(&pending, format!("{name}\n"))?;
        fs::rename(pending, results.join("latest")).context("publish latest benchmark run")?;
    }
    Ok(())
}

async fn measure_cases(
    args: &Args,
    plan: &RunPlan<'_>,
    transport: &str,
    binary: &Path,
    allocation_binary: Option<&Path>,
    output: &Path,
) -> Result<()> {
    let mut randomizer = StdRng::seed_from_u64(1);
    let mut rounds = csv::WriterBuilder::new()
        .has_headers(false)
        .from_path(output.join("rounds.csv"))?;
    for field in [
        "case",
        "driver",
        "round",
        "position",
        "started_unix_ns",
        "client_user_cpu_ns",
        "client_system_cpu_ns",
        "client_instructions",
        "client_allocations",
        "client_requested_bytes",
    ] {
        rounds.write_field(field)?;
    }
    rounds.write_record((0..args.samples.get()).map(|i| format!("elapsed_ns_{i}")))?;

    for key in &plan.cases {
        let (workload, rows) = key
            .rsplit_once('/')
            .expect("case keys end with a row count");
        let mut drivers = plan.drivers.clone();
        drivers.shuffle(&mut randomizer);
        for round in 1..=args.rounds.get() {
            println!("{key} {transport} round {round}: {}", drivers.join(", "));

            for (position, &driver) in drivers.iter().enumerate() {
                let name = format!("{workload}/{driver}/{rows}");
                let allocations = allocation_binary.filter(|_| counts_allocations(driver));
                let measurement = args.measure(binary, allocations, &name).await?;
                rounds.serialize((
                    key,
                    driver,
                    round,
                    position + 1,
                    measurement.started_unix_ns,
                    measurement.client_user_cpu_ns,
                    measurement.client_system_cpu_ns,
                    measurement.client_instructions,
                    measurement.client_allocations,
                    measurement.client_requested_bytes,
                    &measurement.samples,
                ))?;
                rounds.flush()?;
            }

            drivers.rotate_left(1);
            if round.is_multiple_of(drivers.len()) {
                drivers.reverse();
            }
        }
    }
    Ok(())
}
