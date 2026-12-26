mod process;

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use clap::ValueEnum;
use process::{capture, harness_command, measure_round, unix_time_ns};
use rand::{SeedableRng, rngs::StdRng, seq::SliceRandom};
use regex::Regex;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::process::Command;

#[derive(Clone, Copy, ValueEnum)]
enum Suite {
    Queries,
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
    /// PostgreSQL connection URL.
    #[arg(long)]
    url: Option<OsString>,
    /// Absolute path to the PostgreSQL Unix socket file.
    #[arg(long)]
    socket: Option<String>,
    /// Match a regex against workload/row-count or workload/mode/row-count, including cases skipped by default.
    #[arg(long)]
    case: Vec<String>,
    /// Select one or more drivers.
    #[arg(long)]
    driver: Vec<String>,
    #[arg(long, default_value = "12")]
    rounds: NonZeroUsize,
    /// Queries per driver and round.
    #[arg(long, default_value = "500")]
    samples: NonZeroUsize,
}

impl Args {
    fn harness_env(&self) -> Result<Vec<(&'static str, String)>> {
        let mut env = Vec::new();
        if let Some(url) = &self.url {
            env.push((
                "FAST_POSTGRES_BENCH_URL",
                url.to_str()
                    .context("the benchmark URL must be UTF-8")?
                    .to_owned(),
            ));
        }
        if let Some(socket) = &self.socket {
            ensure!(
                Path::new(socket).is_absolute(),
                "--socket requires an absolute path to the PostgreSQL socket file"
            );
            env.push(("FAST_POSTGRES_BENCH_SOCKET", socket.clone()));
        }
        Ok(env)
    }
}

struct Case {
    key: String,
    drivers: BTreeMap<String, String>,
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

async fn build(root: &Path, suite: Suite) -> Result<PathBuf> {
    let feature = match suite {
        Suite::Queries => "diesel-async",
        Suite::Sync => "diesel-sync",
    };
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
        .args(["--features", feature]);

    let output = capture(command, "build the postgres benchmark").await?;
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

struct RunPlan {
    default_cases: BTreeMap<String, Vec<String>>,
    cases: Vec<Case>,
}

async fn discover_cases(
    binary: &Path,
    env: &[(&str, String)],
    args: &Args,
    filters: &[Regex],
) -> Result<RunPlan> {
    let mut command = harness_command(binary, env);
    command.args(["list", args.suite.name()]);
    let listing = capture(command, "list postgres benchmark cases").await?;
    let mut default_cases = BTreeMap::<String, Vec<String>>::new();
    let mut cases = Vec::<Case>::new();
    let mut available = BTreeSet::new();
    for line in listing.lines() {
        let fields = line.split('/').collect::<Vec<_>>();
        let [workload, mode, driver, rows] = fields[..] else {
            bail!("invalid benchmark case {line:?}");
        };
        let key = format!("{workload}/{mode}/{rows}");
        let short = format!("{workload}/{rows}");
        let default = !matches!(
            short.strip_prefix("sync_").unwrap_or(&short),
            "catalog_wide/0" | "wide_text/0"
        );
        if default {
            default_cases
                .entry(key.clone())
                .or_default()
                .push(driver.to_owned());
        }

        let selected = if filters.is_empty() {
            default
        } else {
            let matches = |name: &str| filters.iter().any(|filter| filter.is_match(name));
            [short.as_str(), key.as_str()]
                .into_iter()
                .any(|name| matches(name) || name.strip_prefix("sync_").is_some_and(matches))
        };
        if !selected {
            continue;
        }
        available.insert(driver);

        let case = if let Some(index) = cases.iter().position(|case| case.key == key) {
            &mut cases[index]
        } else {
            cases.push(Case {
                key,
                drivers: BTreeMap::new(),
            });
            cases.last_mut().expect("the matching case was just added")
        };
        case.drivers.insert(driver.to_owned(), line.to_owned());
    }
    ensure!(
        !cases.is_empty(),
        "no benchmark cases matched {:?} for the {} suite",
        args.case,
        args.suite.name()
    );

    if !args.driver.is_empty() {
        let unavailable = args
            .driver
            .iter()
            .map(String::as_str)
            .filter(|driver| !available.contains(driver))
            .collect::<BTreeSet<_>>();
        ensure!(
            unavailable.is_empty(),
            "driver(s) unavailable in the matching cases: {}",
            unavailable.into_iter().collect::<Vec<_>>().join(", ")
        );
        for case in &mut cases {
            case.drivers
                .retain(|driver, _| args.driver.contains(driver));
        }
        cases.retain(|case| !case.drivers.is_empty());
    }
    Ok(RunPlan {
        default_cases,
        cases,
    })
}

fn create_run_directory(results: &Path, suite: Suite) -> Result<PathBuf> {
    fs::create_dir_all(results)
        .with_context(|| format!("create results directory {}", results.display()))?;
    let output = loop {
        let name = format!("{}-{}-{}", unix_time_ns(), suite.name(), std::process::id());
        let output = results.join(name);
        match fs::create_dir(&output) {
            Ok(()) => break output,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(error).with_context(|| format!("create {}", output.display()));
            }
        }
    };
    println!("Results directory: {}", output.display());
    Ok(output)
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
    let mut command = Command::new("uname");
    command.arg("-smr");
    match capture(command, "read the client platform").await {
        Ok(output) => output.trim().to_owned(),
        Err(_) => format!("{}-{}", env::consts::ARCH, env::consts::OS),
    }
}

async fn prepare_database(
    binary: &Path,
    env: &[(&str, String)],
) -> Result<BTreeMap<String, String>> {
    let mut command = harness_command(binary, env);
    command.arg("prepare");
    let output = capture(command, "prepare the PostgreSQL benchmark database").await?;
    let mut settings = BTreeMap::new();
    for line in output.lines() {
        let (name, value) = line
            .split_once(',')
            .context("invalid PostgreSQL setting record")?;
        settings.insert(name.to_owned(), value.to_owned());
    }
    Ok(settings)
}

fn write_metadata(output: &Path, metadata: &Value) -> Result<()> {
    let file = File::create(output.join("metadata.json"))?;
    let mut file = BufWriter::new(file);
    serde_json::to_writer_pretty(&mut file, metadata)?;
    writeln!(file)?;
    file.flush()?;
    Ok(())
}

fn write_json_line(file: &mut BufWriter<File>, record: &Value) -> Result<()> {
    serde_json::to_writer(&mut *file, record)?;
    writeln!(file)?;
    file.flush()?;
    Ok(())
}

fn publish_latest(results: &Path, output: &Path) -> Result<()> {
    let latest = results.join("latest");
    let pending = output.join(".latest");
    let name = output
        .file_name()
        .and_then(|name| name.to_str())
        .expect("run directory names contain a timestamp, suite and process ID");
    let published = (|| -> io::Result<()> {
        let mut file = File::create(&pending)?;
        writeln!(file, "{name}")?;
        file.flush()?;
        drop(file);
        fs::rename(&pending, &latest)
    })();
    if published.is_err() {
        let _ = fs::remove_file(&pending);
    }
    published.with_context(|| format!("publish {}", latest.display()))
}

pub(super) fn run(args: Args) -> Result<()> {
    let env = args.harness_env()?;
    let filters = args
        .case
        .iter()
        .map(|pattern| {
            Regex::new(&format!(r"\A(?:{pattern})\z"))
                .with_context(|| format!("invalid --case regex {pattern:?}"))
        })
        .collect::<Result<Vec<_>>>()?;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(run_bench(args, env, filters))
}

async fn run_bench(args: Args, env: Vec<(&str, String)>, filters: Vec<Regex>) -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask is a subdirectory of the repository");
    let transport = if args.socket.is_some() { "unix" } else { "tcp" };
    let digest = source_hash(root)?;
    let binary = build(root, args.suite).await?;
    let RunPlan {
        default_cases,
        cases,
    } = discover_cases(&binary, &env, &args, &filters).await?;

    let settings = prepare_database(&binary, &env).await?;

    let results = root.join("benches/results");
    let output = create_run_directory(&results, args.suite)?;
    let started = unix_time_ns();
    let host = host_description().await;
    let mut command = Command::new("rustc");
    command.arg("-V");
    let rustc = capture(command, "read the Rust compiler version").await?;
    let mut metadata = json!({
        "arguments": {
            "suite": args.suite.name(),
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
        "client_cpu_affinity": client_cpu_affinity(),
        "rustc": rustc.trim(),
        "source_sha256": digest,
        "postgres": {transport: settings},
    });
    write_metadata(&output, &metadata)?;

    let mut randomizer = StdRng::seed_from_u64(1);
    let mut raw = csv::WriterBuilder::new()
        .terminator(csv::Terminator::CRLF)
        .from_path(output.join("samples.csv"))?;
    let mut stats = BufWriter::new(File::create(output.join("rounds.jsonl"))?);
    raw.write_record([
        "case",
        "transport",
        "round",
        "driver",
        "workload",
        "elapsed_ns",
    ])?;
    for case in cases {
        let mut order = case.drivers.into_iter().collect::<Vec<_>>();
        order.shuffle(&mut randomizer);
        for round in 1..=args.rounds.get() {
            let mut names = order.clone();
            if (round - 1) / names.len() % 2 != 0 {
                names.reverse();
            }
            let offset = (round - 1) % names.len();
            names.rotate_left(offset);
            let driver_order = names
                .iter()
                .map(|(driver, _)| driver.as_str())
                .collect::<Vec<_>>();
            println!(
                "{} {transport} round {round}: {}",
                case.key,
                driver_order.join(", ")
            );

            let measurements =
                measure_round(&binary, &env, args.suite.name(), &names, args.samples.get()).await?;
            for (position, (measurement, (_, name))) in
                measurements.into_iter().zip(&names).enumerate()
            {
                let mut samples = measurement.samples;
                for elapsed in &samples {
                    raw.serialize((
                        &case.key,
                        transport,
                        round,
                        &measurement.driver,
                        name,
                        elapsed,
                    ))?;
                }
                raw.flush()?;

                samples.sort_unstable();
                let count = samples.len();
                let total: u128 = samples.iter().map(|&elapsed| u128::from(elapsed)).sum();
                let percentile = |p: f64| samples[(p * count as f64).ceil() as usize - 1];
                write_json_line(
                    &mut stats,
                    &json!({
                        "case": case.key,
                        "transport": transport,
                        "round": round,
                        "driver": measurement.driver,
                        "position": position + 1,
                        "started_unix_ns": measurement.started_unix_ns,
                        "samples": count,
                        "client_user_cpu_ns": measurement.client_user_cpu_ns,
                        "client_system_cpu_ns": measurement.client_system_cpu_ns,
                        "client_cpu_ns": measurement.client_user_cpu_ns + measurement.client_system_cpu_ns,
                        "mean_ns": total as f64 / count as f64,
                        "p50_ns": percentile(0.50),
                        "p95_ns": percentile(0.95),
                        "p99_ns": percentile(0.99),
                    }),
                )?;
            }
        }
    }
    raw.flush()?;
    stats.flush()?;

    metadata["default_cases"] = json!(default_cases);
    metadata["source_unchanged_during_run"] = json!(digest == source_hash(root)?);
    write_metadata(&output, &metadata)?;
    publish_latest(&results, &output)
}
