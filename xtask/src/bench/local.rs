use std::fs;
use std::path::Path;
use std::process::Stdio;

use anyhow::{Context, Result, ensure};
use tokio::process::Command;

use super::{Args, capture};

#[cfg(target_os = "linux")]
async fn initialize(state: &Path, data: &Path, password: &Path) -> Result<()> {
    use std::fs::{DirBuilder, File};
    use std::io::{Read, Write};
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};

    let version = capture(Command::new("initdb").arg("--version"), "check initdb").await?;
    ensure!(
        version.starts_with("initdb (PostgreSQL) 19."),
        "PostgreSQL 19 required. Run with nix develop path:./nix"
    );

    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(state)?;
    if !password.try_exists()? {
        let mut bytes = [0; 32];
        File::open("/dev/urandom")?.read_exact(&mut bytes)?;
        let mut file = File::options()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(password)?;
        for byte in bytes {
            write!(file, "{byte:02x}")?;
        }
    }

    capture(
        Command::new("initdb")
            .arg("-D")
            .arg(data)
            .args([
                "-U",
                "postgres",
                "--auth-local=trust",
                "--auth-host=scram-sha-256",
            ])
            .arg("--pwfile")
            .arg(password)
            .args(["--no-locale", "--encoding=UTF8"]),
        "initialize the local benchmark cluster",
    )
    .await?;
    Ok(())
}

pub(super) async fn configure(args: &mut Args, root: &Path) -> Result<Option<u64>> {
    const CPU: u64 = 15;
    const PORT: u16 = 38711;
    ensure!(
        cfg!(target_os = "linux"),
        "the local benchmark cluster requires Linux. Use --url for an existing database"
    );
    let state = root.join("benches/.pg");
    let data = state.join("19");
    let password = state.join("password");
    #[cfg(target_os = "linux")]
    if !data.join("PG_VERSION").try_exists()? {
        initialize(&state, &data, &password).await?;
    }

    let status = Command::new("pg_ctl")
        .arg("-D")
        .arg(&data)
        .arg("status")
        .stdout(Stdio::null())
        .status()
        .await
        .context("could not run pg_ctl status")?;
    let directory = state
        .to_str()
        .context("the benchmark directory must be UTF-8")?;
    if status.code() == Some(3) {
        // pg_ctl passes -o to the shell.
        let quoted = directory.replace('\'', "'\\''");
        capture(
            Command::new("taskset")
                .arg("--cpu-list")
                .arg(CPU.to_string())
                .args(["pg_ctl", "-D"])
                .arg(&data)
                .arg("-l")
                .arg(state.join("postgres.log"))
                .arg("-o")
                .arg(format!("-h 127.0.0.1 -p {PORT} -k '{quoted}'"))
                .arg("start"),
            "start the local benchmark cluster",
        )
        .await?;
    } else {
        ensure!(status.success(), "pg_ctl status exited with {status}");
    }

    if args.unix {
        args.socket = Some(format!("{directory}/.s.PGSQL.{PORT}"));
    } else {
        let password = fs::read_to_string(password)?;
        args.url = Some(
            format!(
                "postgresql://postgres:{}@127.0.0.1:{PORT}/postgres",
                password.trim()
            )
            .into(),
        );
    }
    Ok(Some(CPU))
}
