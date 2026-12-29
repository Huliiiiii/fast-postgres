use std::env;
use std::error::Error;
#[cfg(feature = "diesel-sync")]
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use tokio_postgres::config::{Host, SslMode};

pub(super) const FORCE_GENERIC_PLAN: &str = "SET plan_cache_mode = force_generic_plan";
pub(super) const CHECK_TRANSPORT: &str = "SELECT inet_client_addr() IS NULL AS unix_socket";

pub(super) fn assert_transport(database: &Database, driver: &str, unix_socket: bool) {
    assert_eq!(
        unix_socket,
        database.socket_directory.is_some(),
        "{driver} did not use the selected transport",
    );
}

pub type BenchResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

fn parse_socket_path(path: &str) -> BenchResult<(&str, u16)> {
    if !path.starts_with('/') {
        return Err("FAST_POSTGRES_BENCH_SOCKET must be an absolute socket path".into());
    }
    let (directory, filename) = path
        .rsplit_once('/')
        .expect("an absolute Unix path starts with a slash");
    let port_text = filename.strip_prefix(".s.PGSQL.").unwrap_or_default();
    let port = port_text
        .parse::<u16>()
        .ok()
        .filter(|port| *port != 0 && port.to_string() == port_text)
        .ok_or(
            "the benchmark socket filename must be .s.PGSQL.<port> with a port from 1 to 65535",
        )?;
    let directory = if directory.is_empty() { "/" } else { directory };
    Ok((directory, port))
}

#[derive(Clone)]
pub struct Database {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub name: String,
    pub password: Option<String>,
    pub socket_directory: Option<String>,
    socket_path: Option<String>,
}

impl Database {
    pub fn from_env() -> BenchResult<Self> {
        let socket_path = match env::var("FAST_POSTGRES_BENCH_SOCKET") {
            Ok(_) if !cfg!(unix) => {
                return Err("FAST_POSTGRES_BENCH_SOCKET requires a Unix platform".into());
            }
            Ok(path) => Some(path),
            Err(env::VarError::NotPresent) => None,
            Err(env::VarError::NotUnicode(_)) => {
                return Err("FAST_POSTGRES_BENCH_SOCKET must be UTF-8".into());
            }
        };
        let socket = socket_path.as_deref().map(parse_socket_path).transpose()?;
        let url = match env::var("FAST_POSTGRES_BENCH_URL") {
            Ok(url) => url,
            Err(env::VarError::NotPresent) if socket.is_some() => {
                String::from("postgresql:///postgres")
            }
            Err(env::VarError::NotPresent) => {
                String::from("postgresql://postgres@127.0.0.1:5432/postgres")
            }
            Err(env::VarError::NotUnicode(_)) => {
                return Err("the benchmark URL must be UTF-8".into());
            }
        };
        if !url.starts_with("postgresql://") && !url.starts_with("postgres://") {
            return Err("the benchmark URL must start with postgresql:// or postgres://".into());
        }
        if url.contains(['?', '#']) {
            return Err("the benchmark URL does not support a query string or fragment".into());
        }
        let config: tokio_postgres::Config = url
            .parse()
            .map_err(|_| "invalid PostgreSQL benchmark URL")?;

        let (host, port, socket_directory) = if let Some((directory, port)) = socket {
            if !config.get_hosts().is_empty() || !config.get_ports().is_empty() {
                return Err(
                    "the benchmark URL must omit the host and port when a socket path is set"
                        .into(),
                );
            }
            (String::new(), port, Some(directory.to_owned()))
        } else {
            let [Host::Tcp(host)] = config.get_hosts() else {
                return Err("the benchmark URL requires exactly one TCP host".into());
            };
            if host.is_empty() || host.contains([',', '/']) {
                return Err("the benchmark URL requires exactly one TCP host".into());
            }
            let port = config.get_ports().first().copied().unwrap_or(5432);
            (host.clone(), port, None)
        };
        let user = config
            .get_user()
            .filter(|user| !user.is_empty())
            .unwrap_or("postgres");
        let name = config.get_dbname().unwrap_or("postgres");
        let password = config
            .get_password()
            .map(std::str::from_utf8)
            .transpose()
            .map_err(|_| "the benchmark URL password must be UTF-8")?;
        if [host.as_str(), user, name, password.unwrap_or_default()]
            .iter()
            .any(|value| value.contains('\0'))
        {
            return Err("the benchmark URL must not contain a NUL character".into());
        }

        Ok(Self {
            host,
            port,
            user: user.to_owned(),
            name: name.to_owned(),
            password: password.map(str::to_owned),
            socket_directory,
            socket_path,
        })
    }

    pub fn socket_path(&self) -> Option<&str> {
        self.socket_path.as_deref()
    }

    #[cfg(feature = "diesel-sync")]
    pub fn libpq_conninfo(&self) -> BenchResult<String> {
        let host = self.socket_directory.as_deref().unwrap_or(&self.host);
        let port = self.port.to_string();
        let options = [
            ("host", host),
            ("port", &port),
            ("user", &self.user),
            ("dbname", &self.name),
            ("sslmode", "disable"),
            ("gssencmode", "disable"),
        ];
        let mut conninfo = String::new();
        for (key, value) in options.into_iter().chain(
            self.password
                .as_deref()
                .map(|password| ("password", password)),
        ) {
            let value = value.replace('\\', "\\\\").replace('\'', "\\'");
            write!(conninfo, "{key}='{value}' ")?;
        }
        Ok(conninfo)
    }

    pub fn tokio_config(&self) -> tokio_postgres::Config {
        let mut config = tokio_postgres::Config::new();
        if let Some(directory) = &self.socket_directory {
            config.host(directory);
        } else {
            config.host(&self.host);
        }
        config
            .port(self.port)
            .user(&self.user)
            .dbname(&self.name)
            .ssl_mode(SslMode::Disable);
        if let Some(password) = &self.password {
            config.password(password);
        }
        config
    }

    pub async fn connect_tokio(&self) -> BenchResult<tokio_postgres::Client> {
        let (client, driver) = self.tokio_config().connect(tokio_postgres::NoTls).await?;
        tokio::spawn(async move { driver.await.expect("tokio-postgres connection failed") });
        Ok(client)
    }
}

pub(super) async fn verify_local_server(client: &tokio_postgres::Client) -> BenchResult<()> {
    let Some(cpu) = env::var_os("FAST_POSTGRES_BENCH_LOCAL_CPU") else {
        return Ok(());
    };
    let cpu = cpu.to_str().ok_or("invalid local CPU")?;
    let row = client
        .query_one(
            "SELECT current_setting('data_directory'),
                    current_setting('server_version_num')::int / 10000, pg_backend_pid()",
            &[],
        )
        .await?;
    let directory: &str = row.get(0);
    let major: i32 = row.get(1);
    let backend: i32 = row.get(2);
    let data = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(".pg/19")
        .canonicalize()?;
    if major != 19 || Path::new(directory) != data {
        return Err(format!(
            "expected PostgreSQL 19 at {}, got PostgreSQL {major} at {directory}",
            data.display()
        )
        .into());
    }

    let pid = fs::read_to_string(data.join("postmaster.pid"))?;
    let server = pid
        .lines()
        .next()
        .ok_or("missing postmaster PID")?
        .parse::<i32>()?;
    for pid in [server, backend] {
        let status = fs::read_to_string(format!("/proc/{pid}/status"))?;
        let cpus = status
            .lines()
            .find_map(|line| line.strip_prefix("Cpus_allowed_list:"))
            .ok_or("missing PostgreSQL CPU affinity")?;
        if cpus.trim() != cpu {
            return Err(format!("PostgreSQL process {pid} must run on CPU {cpu}").into());
        }
    }
    Ok(())
}

pub(super) async fn print_server_settings(client: &tokio_postgres::Client) {
    client.batch_execute(FORCE_GENERIC_PLAN).await.unwrap();
    let rows = client
        .query(
            "SELECT name, setting FROM pg_catalog.pg_settings WHERE name IN (
                 'server_version', 'shared_buffers', 'jit', 'plan_cache_mode',
                 'fsync', 'synchronous_commit', 'checkpoint_timeout', 'max_wal_size'
             ) ORDER BY name",
            &[],
        )
        .await
        .unwrap();
    for row in rows {
        let name: &str = row.get(0);
        let value: &str = row.get(1);
        println!("{name},{value}");
    }
}
