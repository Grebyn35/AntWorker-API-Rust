//! Test support (TEST-05, TEST-09).
//!
//! [`Api`] runs the routes in process, and checks every response, and the body of every typed
//! request, against their OpenAPI document (API-17). A body set raw with `Call::body` is not
//! checked.
//!
//! Every test gets a database of its own, on the tests' Postgres, whose data is in memory. A
//! migrated one is cloned from a template that the production `migrate` migrated.
//! `Admin::create_roles` and `Admin::grant_database`, the steps that `bootstrap` runs, create the
//! roles and grants, so the API under test connects as `app` with exactly its production
//! privileges. Settings come from the environment, or from `.env` when a test runs outside
//! `just`, with the tests' Postgres in place of the development Postgres.
#![expect(
    clippy::disallowed_types,
    reason = "the harness creates and drops databases and roles, and arranges tests on raw \
              connections, none of which a unit of work can do"
)]

pub mod announcements;
pub mod api;
pub mod audit;
// part: files
pub mod bucket;
// end part: files
pub mod budgets;
pub mod cleanup;
mod contract;
pub mod counts;
pub mod email_change;
pub mod events;
// part: files
pub mod files;
// end part: files
pub mod fixtures;
// part: invitations
pub mod invitations;
// end part: invitations
pub mod jobs;
pub mod lists;
pub mod mailbox;
pub mod operator;
pub mod password_reset;
pub mod providers;
pub mod proxy;
// part: files
pub mod scanner;
// end part: files
pub mod second_factors;
mod sent;
pub mod streams;
// part: superadmins
pub mod superadmins;
// end part: superadmins
pub mod terms;
pub mod upstream;
pub mod users;
pub mod verification;
pub mod workspaces;

use std::{
    ffi::{OsStr, OsString},
    hash::{DefaultHasher, Hash, Hasher},
    io::{self, BufRead, BufReader},
    net::{Ipv4Addr, SocketAddr},
    path::Path,
    process::{Child, Command, Output, Stdio},
    sync::{
        Mutex,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use opentelemetry_proto::tonic::trace::v1::{Span, span::SpanKind};
use platform::{
    blocking::Workers,
    config::BootstrapConfig,
    db::{Admin, Database, DatabaseUrl, migrate, testing},
    errors::Held,
    telemetry::testing::collector::{Collector, Received},
};
use serde_json::Value;
use sqlx::{AssertSqlSafe, Connection, PgConnection, migrate::Migrator};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    sync::{OnceCell, mpsc},
};

pub use api::{Api, Options};
pub use proxy::Proxy;

/// The API binary that Cargo built for the tests.
pub const BINARY: &str = env!("CARGO_BIN_EXE_antworker-api");

/// The binary's name, which is the service's name in its telemetry (OBS-02).
pub fn service_name() -> &'static str {
    Path::new(BINARY)
        .file_stem()
        .and_then(|name| name.to_str())
        .expect("the binary's name")
}

/// The client of a unit of work that a test opens itself, as a route opens one for a request.
pub fn client() -> platform::types::Client {
    platform::types::Client {
        ip: "198.51.100.20".parse().unwrap(),
        user_agent: Some("tests".to_owned()),
    }
}

/// `bytes` in lowercase hexadecimal, as a trace's or a span's ID is written, and as Postgres's
/// `decode(..., 'hex')` reads them.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A port of the loopback address that refuses every connection while this value lives: a
/// socket holds it bound and never listens, so no server of another test takes the port
/// between the moment a test gets it and the moment the test's code connects to it.
pub struct ClosedPort {
    address: SocketAddr,
    _bound: tokio::net::TcpSocket,
}

impl ClosedPort {
    /// The address that refuses connections.
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// The address's port.
    pub fn port(&self) -> u16 {
        self.address.port()
    }
}

/// A port of the loopback address that nothing listens on, held until the value is dropped.
pub fn closed_port() -> ClosedPort {
    let bound = tokio::net::TcpSocket::new_v4().unwrap();
    bound
        .bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
        .unwrap();
    ClosedPort {
        address: bound.local_addr().unwrap(),
        _bound: bound,
    }
}

/// Whether `span` is the server span of the request in the trace `trace`, which also holds a
/// span for each of the request's database transactions (PLATFORM-104).
pub fn is_the_request_s(span: &Span, trace: &str) -> bool {
    hex(&span.trace_id) == trace && span.kind == i32::from(SpanKind::Server)
}

/// The spans among `received` whose parent is `parent`.
pub fn children<'a>(received: &'a Received, parent: &Span) -> Vec<&'a Span> {
    received
        .spans()
        .into_iter()
        .map(|(_, span)| span)
        .filter(|span| span.parent_span_id == parent.span_id)
        .collect()
}

/// `body`, a JSON object, with the fields of `extra`, another, added, in place of its own of the
/// same names.
pub fn with_fields(mut body: Value, extra: Value) -> Value {
    body.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    body
}

/// How often the hub checks its listener, for readiness (PLATFORM-061), and tries again what it
/// owes (PLATFORM-033), as `platform::events` checks it.
pub const CHECK_INTERVAL: Duration = Duration::from_secs(5);

/// How long the listener's check waits for the database before it counts as failed, as
/// `platform::db` waits.
pub const CHECK_TIMEOUT: Duration = Duration::from_secs(2);

/// The port of the tests' Postgres, whose data is in memory, as `compose.yaml` publishes it on
/// the loopback address: the tests' databases are on that server, with the roles and the
/// passwords that the settings name for the development Postgres.
const TESTS_POSTGRES: u16 = 5433;

/// The advisory lock that serializes creating the roles and the template, across processes.
const SETUP_LOCK: i64 = 7_300_154_123;

/// The template every migrated test database is cloned from, created once per process.
static TEMPLATE: OnceCell<String> = OnceCell::const_new();

/// Numbers the databases and roles this process creates.
static NEXT: AtomicU32 = AtomicU32::new(0);

/// A database for one test, with the roles' grants. Dropping it leaves the database and the
/// roles the test created to the process's cleanup, which drops them (OPS-21).
pub struct TestDatabase {
    name: String,
    settings: BootstrapConfig,
    /// The roles the test created. A lock that a panic poisoned still holds whole names, since
    /// each change of them is one push or one take, so it is taken as it is.
    roles: Mutex<Vec<String>>,
    // part: files
    /// The bucket of files' bytes that the test's API uses, once it has created it.
    bucket: OnceCell<String>,
    // end part: files
}

impl TestDatabase {
    /// A database migrated with the API's migrations.
    pub async fn migrated() -> Self {
        let settings = settings();
        let template = template(&settings).await;
        Self::create(settings, Some(template)).await
    }

    /// A database with the roles' grants and no migrations.
    pub async fn empty() -> Self {
        let settings = settings();
        template(&settings).await;
        Self::create(settings, None).await
    }

    async fn create(settings: BootstrapConfig, template: Option<&str>) -> Self {
        cleanup::room().await;
        let name = unique(&settings, "test");
        let mut admin = connect(&settings.admin).await;
        let template = template
            .map(|template| format!(" TEMPLATE {}", identifier(template)))
            .unwrap_or_default();
        execute(
            &mut admin,
            &format!("CREATE DATABASE {}{template}", identifier(&name)),
        )
        .await;
        close(admin).await;
        let database = Self {
            name,
            settings,
            roles: Mutex::default(),
            // part: files
            bucket: OnceCell::new(),
            // end part: files
        };
        let mut grants = Admin::connect(&database.admin_url())
            .await
            .expect("connect as the administrator");
        grants
            .grant_database()
            .await
            .expect("grant the roles their privileges");
        grants.close().await.expect("close the connection");
        database
    }

    // part: files
    /// The bucket of files' bytes of the test's API, named after the database, which the first
    /// call creates, and the process's cleanup empties and deletes once the test has ended
    /// (OPS-21).
    pub async fn bucket(&self) -> String {
        self.bucket
            .get_or_init(|| async {
                let name = bucket::name(&self.name);
                bucket::create(&name).await;
                name
            })
            .await
            .clone()
    }
    // end part: files

    /// The database's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Drops the databases and the roles that the test processes that run no more left, as the
    /// first test of a process does before it creates any (OPS-21).
    // part: files
    /// Their buckets go with them, and those whose database has gone.
    // end part: files
    pub async fn drop_what_earlier_runs_left(&self) {
        cleanup::drop_left_by_others(&self.settings.admin).await;
    }

    /// The URL the API connects with, as `app`.
    pub fn app_url(&self) -> DatabaseUrl {
        self.settings.app.with_database(&self.name)
    }

    /// The URL `migrate` connects with, as `owner`.
    pub fn owner_url(&self) -> DatabaseUrl {
        self.settings.owner.with_database(&self.name)
    }

    fn admin_url(&self) -> DatabaseUrl {
        self.settings.admin.with_database(&self.name)
    }

    /// The settings `bootstrap` reads, pointing at this database.
    pub fn bootstrap_config(&self) -> BootstrapConfig {
        BootstrapConfig {
            environment: self.settings.environment,
            admin: self.admin_url(),
            owner: self.owner_url(),
            app: self.app_url(),
        }
    }

    /// Runs `operation` while holding the lock that the tests of every process take before
    /// they change the roles. Roles belong to the whole server, so two tests that run
    /// `bootstrap` at once would update the same roles and fail with "tuple concurrently
    /// updated".
    pub async fn with_roles_locked<T>(&self, operation: impl Future<Output = T>) -> T {
        let mut admin = connect(&self.settings.admin).await;
        execute(
            &mut admin,
            &format!("SELECT pg_advisory_lock({SETUP_LOCK})"),
        )
        .await;
        let result = operation.await;
        // Ending the session releases the lock.
        close(admin).await;
        result
    }

    /// Runs the API binary with `args`, as an operator would, with its database settings
    /// pointing at this database and `env` added to its environment, in place of any of those
    /// settings that it names. Returns its exit status and everything it printed.
    pub async fn run_api<V: AsRef<OsStr>>(&self, args: &[&str], env: &[(&str, V)]) -> Output {
        run(self.api_command(args, env)).await
    }

    /// Starts `serve` from the API binary, as an operator would, on a free port of 127.0.0.1,
    /// with its database settings pointing at this database and `env` added to its
    /// environment, in place of any of those settings that it names. It returns once the server
    /// listens, which it does before it builds its services, which read the database, so a test
    /// that cuts the database off waits for the readiness probe first (TEST-06).
    pub async fn serve(&self, env: &[(&str, &str)]) -> Server {
        let mut command = self.api_command(&["serve"], env);
        command.env("LISTEN_ADDR", "127.0.0.1:0");
        // The last value of a setting is the one the binary reads.
        let production = env
            .iter()
            .rev()
            .find(|(name, _)| *name == "ENVIRONMENT")
            .is_some_and(|(_, environment)| *environment == "production");
        Server::start(command, production).await
    }

    /// Starts `serve` as [`TestDatabase::serve`] does, in production, exporting its telemetry to
    /// `collector`, and with `env` in place of any of those settings that it names.
    pub async fn exporting_to(&self, collector: &Collector, env: &[(&str, &str)]) -> Server {
        let endpoint = collector.endpoint();
        let mut settings = vec![
            ("ENVIRONMENT", "production"),
            ("OTEL_EXPORTER_OTLP_ENDPOINT", endpoint.as_str()),
        ];
        settings.extend_from_slice(env);
        self.serve(&settings).await
    }

    fn api_command<V: AsRef<OsStr>>(&self, args: &[&str], env: &[(&str, V)]) -> Command {
        let mut command = Command::new(BINARY);
        // The development origins that `.env` lists are plain `http`, which every environment
        // but development refuses (PLATFORM-058), so a test names the origins it needs.
        command.args(args).env("CORS_ALLOWED_ORIGINS", "");
        // part: files
        // The development bucket's endpoint is plain `http`, which production refuses
        // (PLATFORM-076), so the binary's bucket names no host (RFC 6761), which `serve` reaches
        // only when asked; a test that stores a file runs the API in process.
        command.env("S3_ENDPOINT", "https://bucket.invalid");
        // end part: files
        // The test's database on the tests' Postgres, as `settings` reaches it.
        for setting in ["DATABASE_ADMIN_URL", "DATABASE_OWNER_URL", "DATABASE_URL"] {
            let mut url =
                url::Url::parse(&std::env::var(setting).expect(setting)).expect("a database URL");
            url.set_path(&self.name);
            url.set_ip_host(Ipv4Addr::LOCALHOST.into()).expect("a host");
            url.set_port(Some(TESTS_POSTGRES)).expect("a port");
            command.env(setting, url.as_str());
        }
        // After the database's settings, so that a test may name a database of its own, such as
        // one that no connection reaches.
        command.envs(env.iter().map(|(name, value)| (name, value)));
        command
    }

    /// The most connections the pool from [`TestDatabase::app`] opens.
    pub const POOL_SIZE: u32 = 4;

    /// The API's pool, after the startup checks against the API's migrations.
    pub async fn app(&self) -> Database {
        Database::connect(&self.app_url(), Self::POOL_SIZE, &app::MIGRATIONS)
            .await
            .expect("connect as app")
    }

    /// The API's connections as `app`, through `proxy`.
    pub async fn app_through(&self, proxy: &Proxy) -> Database {
        Database::connect(
            &self.app_url().through(proxy.port()),
            Self::POOL_SIZE,
            &app::MIGRATIONS,
        )
        .await
        .expect("connect as app through the proxy")
    }

    /// A listener of the access-change signals that units of work send at commit (ADR-0035).
    pub async fn signals(&self) -> Signals {
        Signals(
            testing::listen(&self.owner_url())
                .await
                .expect("listen for the signals"),
        )
    }

    /// Runs `sql` as `owner`, through which a test arranges the database (TEST-05), such as the
    /// rows of the API's tables, or a privilege that `app` holds on one of them.
    pub async fn owner_executes(&self, sql: &str) {
        let mut owner = connect(&self.owner_url()).await;
        execute(&mut owner, sql).await;
        close(owner).await;
    }

    /// A connection as `owner` that the test holds, to keep a transaction open while the API
    /// works, which [`execute_on`] runs statements on.
    pub async fn owner_connection(&self) -> PgConnection {
        connect(&self.owner_url()).await
    }

    /// A connection as `owner` that the test holds, in a transaction that has run `sql`, such as
    /// one that locks a row, until the test ends it with [`execute_on`].
    pub async fn holding(&self, sql: &str) -> PgConnection {
        let mut held = self.owner_connection().await;
        execute(&mut held, "BEGIN").await;
        execute(&mut held, sql).await;
        held
    }

    /// Runs `sql` as the administrator, to arrange what no role of the API may do.
    pub async fn admin_executes(&self, sql: &str) {
        let mut admin = connect(&self.admin_url()).await;
        execute(&mut admin, sql).await;
        close(admin).await;
    }

    /// Makes the database refuse `app`: it revokes `app`'s right to connect, then ends its open
    /// connections. Each runs in a transaction of its own, so a connection that a pool opens again
    /// as its old ones end meets the revoked right; in one transaction, such a connection could
    /// open before the right's revocation committed, and outlive the end of the others.
    pub async fn cut_off_app(&self) {
        let name = self.name();
        self.admin_executes(&format!(
            "REVOKE CONNECT ON DATABASE \"{name}\" FROM PUBLIC, app"
        ))
        .await;
        self.admin_executes(&format!(
            "SELECT pg_terminate_backend(pid) FROM pg_stat_activity \
             WHERE datname = '{name}' AND usename = 'app'"
        ))
        .await;
    }

    /// Lets `app` connect to the database again after [`TestDatabase::cut_off_app`]: it grants
    /// `app` the right to connect, which a pool's next connection meets.
    pub async fn let_app_in(&self) {
        let name = self.name();
        self.admin_executes(&format!("GRANT CONNECT ON DATABASE \"{name}\" TO app"))
            .await;
    }

    /// The first column of every row `sql` returns, run as `owner` (TEST-05), such as the stored
    /// state that a test asserts on, or the ID of a row that it inserts.
    pub async fn owner_reads(&self, sql: &str) -> Vec<String> {
        reads(&self.owner_url(), sql).await
    }

    /// The first column of every row `sql` returns, read as the administrator, for state that
    /// only an administrator may read, such as password verifiers.
    pub async fn admin_reads(&self, sql: &str) -> Vec<String> {
        reads(&self.admin_url(), sql).await
    }

    /// Runs `sql` on a connection with `url`, and returns the database's error message if it
    /// fails.
    #[expect(
        clippy::disallowed_methods,
        reason = "raw SQL arranges and reads what no unit of work may (TEST-05)"
    )]
    pub async fn try_execute(&self, url: &DatabaseUrl, sql: &str) -> Result<(), String> {
        let mut conn = connect(url).await;
        let result = sqlx::raw_sql(AssertSqlSafe(sql.to_owned()))
            .execute(&mut conn)
            .await
            .map(|_| ())
            .map_err(|error| error.to_string());
        close(conn).await;
        result
    }

    /// The value of a setting for a connection with `url`.
    pub async fn setting(&self, url: &DatabaseUrl, name: &str) -> String {
        let mut conn = connect(url).await;
        let value = sqlx::query_scalar!(r#"SELECT current_setting($1) AS "value!""#, name)
            .fetch_one(&mut conn)
            .await
            .expect("read the setting");
        close(conn).await;
        value
    }

    /// The migration versions recorded in this database, in order.
    pub async fn applied_versions(&self) -> Vec<i64> {
        let mut owner = connect(&self.owner_url()).await;
        let versions = sqlx::query_scalar!("SELECT version FROM _sqlx_migrations ORDER BY version")
            .fetch_all(&mut owner)
            .await
            .expect("read the applied migrations");
        close(owner).await;
        versions
    }

    /// Each table in the schema, other than the migrations table, with its owner, by name.
    pub async fn tables(&self) -> Vec<(String, String)> {
        let mut owner = connect(&self.owner_url()).await;
        let tables = sqlx::query!(
            r#"
            SELECT tablename AS "name!", tableowner AS "owner!"
            FROM pg_tables
            WHERE schemaname = 'public' AND tablename <> '_sqlx_migrations'
            ORDER BY tablename
            "#
        )
        .fetch_all(&mut owner)
        .await
        .expect("read the tables");
        close(owner).await;
        tables.into_iter().map(|t| (t.name, t.owner)).collect()
    }

    /// Creates a login role for this test only, with `attributes` such as `SUPERUSER`, and
    /// returns its name and a URL that connects to this database as it.
    pub async fn role(&self, attributes: &str) -> (String, DatabaseUrl) {
        let name = unique(&self.settings, "role");
        self.roles.lock().held().push(name.clone());
        self.admin_executes(&format!(
            "CREATE ROLE {} LOGIN PASSWORD '{name}' {attributes}",
            identifier(&name)
        ))
        .await;
        let (host, port) = testing::address(&self.settings.admin);
        let url = format!("postgres://{name}:{name}@{host}:{port}/{}", self.name)
            .parse()
            .expect("a role URL");
        (name, url)
    }
}

impl Drop for TestDatabase {
    /// Leaves the database and the roles the test created to the process's cleanup, and never
    /// waits for it: the test's own runtime has yet to end what it holds, such as a connection
    /// that the API's pool was opening, which the database's drop waits for.
    // part: files
    /// The test's bucket goes to the cleanup with them.
    // end part: files
    fn drop(&mut self) {
        cleanup::leave(cleanup::Leftover {
            database: self.name.clone(),
            roles: std::mem::take(self.roles.get_mut().held()),
            // part: files
            bucket: self.bucket.take(),
            // end part: files
        });
    }
}

/// Runs the API binary with `args`, with `env` as its whole environment, for a subcommand that
/// reads no database settings.
pub async fn run_binary(args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut command = Command::new(BINARY);
    command.args(args).env_clear().envs(env.iter().copied());
    // Windows can't open a socket in a process whose environment lacks SystemRoot.
    if let Some(root) = std::env::var_os("SystemRoot") {
        command.env("SystemRoot", root);
    }
    run(command).await
}

async fn run(mut command: Command) -> Output {
    #[expect(
        clippy::disallowed_methods,
        reason = "the test support may block, and waits for the binary on a thread of its own"
    )]
    let ran = tokio::task::spawn_blocking(move || command.output());
    ran.await
        .expect("the thread that runs the API binary")
        .expect("run the API binary")
}

/// Sends a request with `method` to `path` on `address`, with `headers`, over a connection of
/// its own, and returns the whole response as text: the status line, the headers and the body.
pub async fn http_request(
    address: SocketAddr,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
) -> io::Result<String> {
    http_exchange(address, method, path, headers, "").await
}

/// Sends a request as [`http_request`] does, with `body` after its headers, which declare the
/// body's length if it has one.
pub async fn http_exchange(
    address: SocketAddr,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: impl AsRef<[u8]>,
) -> io::Result<String> {
    let mut stream = TcpStream::connect(address).await?;
    let headers: String = headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}\r\n"))
        .collect();
    let mut request =
        format!("{method} {path} HTTP/1.1\r\nHost: api\r\n{headers}Connection: close\r\n\r\n")
            .into_bytes();
    request.extend_from_slice(body.as_ref());
    stream.write_all(&request).await?;
    let mut response = String::new();
    stream.read_to_string(&mut response).await?;
    Ok(response)
}

/// A running `serve`, whose stdout a test reads line by line. Dropping it kills the process.
pub struct Server {
    child: Child,
    lines: mpsc::UnboundedReceiver<String>,
    address: SocketAddr,
    started: Vec<Value>,
    /// Whether it runs in production, which writes each line as JSON, where development and the
    /// tests' environment write them for people (OBS-01).
    production: bool,
}

impl Server {
    async fn start(mut command: Command, production: bool) -> Self {
        let mut child = command
            .stdout(Stdio::piped())
            .spawn()
            .expect("start the API binary");
        let stdout = child.stdout.take().expect("the binary's stdout");
        let (send, lines) = mpsc::unbounded_channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        let mut server = Self {
            child,
            lines,
            address: SocketAddr::from(([127, 0, 0, 1], 0)),
            started: Vec::new(),
            production,
        };
        loop {
            let line = server.line(|_| true).await;
            let listening = line["message"] == "listening";
            server.started.push(line);
            if listening {
                break;
            }
        }
        let port = server.listening()["server.port"]
            .as_u64()
            .expect("the port it listens on");
        server.address.set_port(u16::try_from(port).unwrap());
        server
    }

    /// The address the server listens on.
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// The line the server wrote when it started listening.
    pub fn listening(&self) -> &Value {
        self.started
            .last()
            .expect("the line it wrote when it started listening")
    }

    /// Each line for which `matches` holds among those the server wrote up to the one it wrote
    /// when it started listening, in order.
    pub fn started(&self, matches: impl Fn(&Value) -> bool) -> Vec<&Value> {
        self.started.iter().filter(|line| matches(line)).collect()
    }

    /// The next line the server writes for which `matches` holds, as JSON. Panics if the
    /// server exits first, or if a line of a server in production isn't JSON. A line written for
    /// people is `{"text": <the line>}`, without its escape codes, and the line of `listening`
    /// also gives its `message` and its `server.port`.
    pub async fn line(&mut self, matches: impl Fn(&Value) -> bool) -> Value {
        loop {
            let line = self
                .lines
                .recv()
                .await
                .expect("the server exited before writing the line");
            let value = self.read(&line);
            if matches(&value) {
                return value;
            }
        }
    }

    /// `line`, one that the server wrote, as JSON, as [`Server::line`] gives it.
    fn read(&self, line: &str) -> Value {
        if self.production {
            serde_json::from_str(line)
                .map_err(|_| format!("a line that isn't JSON: {line}"))
                .unwrap()
        } else {
            for_people(line)
        }
    }

    /// Sends a request with `method` to `path`, with `headers`, and returns the whole response
    /// as text.
    pub async fn request(&self, method: &str, path: &str, headers: &[(&str, &str)]) -> String {
        http_request(self.address, method, path, headers)
            .await
            .expect("a response from the server")
    }

    /// Sends `body` with `method` to `path`, with `headers` and the body's length, and returns the
    /// answer's status, and its body as JSON, or null for a body that isn't JSON.
    pub async fn send(
        &self,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> (u16, Value) {
        sent::sent(method, path);
        let length = body.len().to_string();
        let mut headers = headers.to_vec();
        headers.push(("content-length", &length));
        let answer = http_exchange(self.address, method, path, &headers, body)
            .await
            .expect("a response from the server");
        let (head, body) = answer.split_once("\r\n\r\n").expect("a head and a body");
        let status = head
            .split(' ')
            .nth(1)
            .and_then(|status| status.parse().ok())
            .expect("a status");
        (status, serde_json::from_str(body).unwrap_or(Value::Null))
    }

    /// Sends the server SIGTERM, as an operator's stop does, and waits until it has exited, which
    /// it does once it has written out its telemetry (PLATFORM-062, PLATFORM-068), so a collector
    /// that it exported to then holds every count it made. Returns each line that it wrote after
    /// the last one that [`Server::line`] read, as that reads them, and panics as that does on a
    /// line of a server in production that isn't JSON.
    pub async fn stop(mut self) -> Vec<Value> {
        let mut kill = Command::new("kill");
        kill.args(["-TERM", &self.child.id().to_string()]);
        let signalled = run(kill).await;
        assert!(signalled.status.success(), "{signalled:?}");
        let mut lines = Vec::new();
        // Its stdout closes as it exits.
        while let Some(line) = self.lines.recv().await {
            lines.push(self.read(&line));
        }
        lines
    }

    /// Sends `body` as JSON to `path`, in the trace `trace`, whose ID is 32 hexadecimal digits,
    /// and returns the whole response as text.
    pub async fn post_in_trace(&self, path: &str, body: &Value, trace: &str) -> String {
        let body = body.to_string();
        http_exchange(
            self.address,
            "POST",
            path,
            &[
                ("traceparent", &format!("00-{trace}-b7ad6b7169203331-01")),
                ("content-type", "application/json"),
                ("content-length", &body.len().to_string()),
            ],
            &body,
        )
        .await
        .expect("a response from the server")
    }
}

/// A line that a server writes for people, as [`Server::line`] gives it: development's format,
/// `<time> <level> <target>: <message> <name>=<value> ...`, with the escape codes of its colors.
fn for_people(line: &str) -> Value {
    let mut text = String::new();
    let mut chars = line.chars();
    while let Some(char) = chars.next() {
        if char == '\u{1b}' {
            // An escape code runs to its letter.
            chars.find(char::is_ascii_alphabetic);
        } else {
            text.push(char);
        }
    }
    let mut value = serde_json::json!({ "text": text });
    let port = text
        .split_once(": listening ")
        .and_then(|(_, fields)| fields.split_once("server.port="))
        .and_then(|(_, port)| port.split(' ').next()?.parse::<u16>().ok());
    if let Some(port) = port {
        value["message"] = "listening".into();
        value["server.port"] = port.into();
    }
    value
}

impl Drop for Server {
    fn drop(&mut self) {
        // Killing a process that has exited already succeeds.
        let stopped = self.child.kill().and_then(|()| self.child.wait());
        if !std::thread::panicking() {
            stopped.expect("stop the API binary");
        }
    }
}

/// A value that isn't valid Unicode, which the process environment can still hold.
pub fn not_unicode() -> OsString {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        OsString::from_vec(vec![b'i', b'n', b'f', b'o', 0x80])
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        OsString::from_wide(&[u16::from(b'i'), u16::from(b'n'), 0xD800])
    }
}

/// A text that normalizing to Unicode Normalization Form C (NFC) lengthens, which [`lengthened`]
/// gives.
pub struct Lengthened {
    /// The text as a request sends it.
    pub given: String,
    /// The text once normalized, as the API keeps it.
    pub normalized: String,
}

/// A text of `chars` characters once normalized to NFC, and of `chars.div_ceil(2)` as given:
/// copies of U+0958, which NFC writes as two characters, U+0915 U+093C, after an `a` when `chars`
/// is odd. So a bound of N characters, from 1, on a text as given and once normalized, as
/// `platform::types::one_line` checks one, refuses the text of N + 1 by its count once normalized
/// alone.
pub fn lengthened(chars: usize) -> Lengthened {
    let start = if chars % 2 == 1 { "a" } else { "" };
    Lengthened {
        given: format!("{start}{}", "\u{958}".repeat(chars / 2)),
        normalized: format!("{start}{}", "\u{915}\u{93c}".repeat(chars / 2)),
    }
}

/// Runs `sql` through `executor`, such as a unit of work's.
pub async fn execute_on(executor: &mut PgConnection, sql: &str) {
    execute(executor, sql).await;
}

/// The condition on a row of `pg_stat_activity` that holds while its session waits on a lock: a
/// request of the session's for a lock that the server hasn't granted, which `pg_locks` lists for
/// as long as the wait goes on. The session's wait event isn't read: it can read none for a moment
/// while the session still waits, so a test that read it once could find the wait ended (TEST-06).
pub const WAITING_ON_A_LOCK: &str = "pid IN (SELECT pid FROM pg_locks WHERE NOT granted)";

/// Waits until at least `count` queries of the test database wait on a lock, as
/// [`WAITING_ON_A_LOCK`] reads one, as the administrator sees them: other roles see only their
/// own sessions' queries. The requests the test
/// sent lead there, so the wait has no bound of its own (TEST-06). A request that is refused
/// before it reaches its lock never leads there, and the test then hangs rather than failing: one
/// sent with the tokens that a proof replaced answers 401 first (AUTH-095), so a test that
/// re-authenticates, or changes the password, sends what follows with the tokens of that answer.
pub async fn queries_wait_on_locks(db: &TestDatabase, count: usize) {
    let sql = format!(
        "SELECT count(*)::text FROM pg_stat_activity \
         WHERE datname = '{}' AND {WAITING_ON_A_LOCK}",
        db.name()
    );
    loop {
        let waiting: usize = db.admin_reads(&sql).await[0].parse().unwrap_or(0);
        if waiting >= count {
            return;
        }
        tokio::task::yield_now().await;
    }
}

/// The text of each query of the test database that waits on a lock, as [`WAITING_ON_A_LOCK`]
/// reads one, as the administrator sees them, so a test shows which of a request's statements
/// waits.
pub async fn queries_waiting_on_locks(db: &TestDatabase) -> Vec<String> {
    db.admin_reads(&format!(
        "SELECT query FROM pg_stat_activity WHERE datname = '{}' AND {WAITING_ON_A_LOCK}",
        db.name()
    ))
    .await
}

/// Waits until a query of the test database whose text holds `text` waits on a lock: the state
/// that the outcome of a race depends on, rather than any wait, which another statement may end
/// before the list is read (TEST-06).
pub async fn query_waits_on_a_lock(db: &TestDatabase, text: &str) {
    while !queries_waiting_on_locks(db)
        .await
        .iter()
        .any(|query| query.contains(text))
    {
        tokio::task::yield_now().await;
    }
}

/// What `request` answers, or none once a query of the test database waits on a lock first: a
/// test holds a lock that a request must not wait for, such as one on a row that it reads only
/// once a limit lets it through, and the request answers, or comes to wait on the lock, with no
/// bound of its own (TEST-06).
pub async fn answer_before_a_lock_wait<T>(
    db: &TestDatabase,
    request: impl std::future::Future<Output = T>,
) -> Option<T> {
    tokio::select! {
        answer = request => Some(answer),
        () = queries_wait_on_locks(db, 1) => None,
    }
}

/// What `request` answers while a transaction of the test holds `sql`, such as a lock of what the
/// request must not wait for, once it asserts that the request answered before a query of the
/// test database waited on a lock, as [`answer_before_a_lock_wait`] tells.
pub async fn answer_while_holding(
    db: &TestDatabase,
    sql: &str,
    request: impl std::future::Future<Output = api::Response>,
) -> api::Response {
    let mut held = db.holding(sql).await;

    let answer = answer_before_a_lock_wait(db, request).await;

    execute_on(&mut held, "COMMIT").await;
    assert!(answer.is_some(), "the request waited on a lock first");
    answer.unwrap()
}

/// Sends `request`, one beyond its limit, while a transaction of the test holds `sql`, such as a
/// lock of what the request must not read before it counts, and asserts that it answered 429
/// `request.rate_limited` before a query of the test database waited on a lock, as
/// [`answer_while_holding`] tells.
pub async fn limited_while_holding(
    db: &TestDatabase,
    sql: &str,
    request: impl std::future::Future<Output = api::Response>,
) {
    let refused = answer_while_holding(db, sql, request).await;

    assert_eq!(refused.status, 429, "{}", refused.json());
    assert_eq!(refused.json()["code"], "request.rate_limited");
}

fn settings() -> BootstrapConfig {
    if let Err(error) = dotenvy::dotenv() {
        assert!(error.not_found(), "can't read .env: {error}");
    }
    let settings = platform::config::from_process()
        .bootstrap()
        .expect("DATABASE_ADMIN_URL, DATABASE_OWNER_URL and DATABASE_URL; run `just setup`");
    BootstrapConfig {
        admin: settings.admin.through(TESTS_POSTGRES),
        owner: settings.owner.through(TESTS_POSTGRES),
        app: settings.app.through(TESTS_POSTGRES),
        ..settings
    }
}

/// The name of the template database, which holds the API's migrations. The first test in a
/// process creates the roles, and creates the template unless one with the same migrations
/// exists, all under an advisory lock that other test processes wait on. Creating it drops the
/// templates of other migrations, so two test runs whose migrations differ, such as the
/// repository's and those of a copy that holds another module, fail each other's tests when they
/// run at once.
///
/// The drop reads the templates named after the administrator's database, so it leaves those of
/// a run whose administrator's URL named another database, whether built or left as
/// `<name>_building` by a run killed while it built.
async fn template(settings: &BootstrapConfig) -> &'static str {
    TEMPLATE
        .get_or_init(|| async {
            let name = format!(
                "{}_template_{:016x}",
                settings.admin.database(),
                fingerprint(&app::MIGRATIONS)
            );
            let mut admin = connect(&settings.admin).await;
            execute(
                &mut admin,
                &format!("SELECT pg_advisory_lock({SETUP_LOCK})"),
            )
            .await;
            cleanup::start(&settings.admin).await;
            let mut roles = Admin::connect(&settings.admin)
                .await
                .expect("connect as the administrator");
            roles
                .create_roles(&settings.owner, &settings.app, &Workers::new())
                .await
                .expect("create the roles");
            roles.close().await.expect("close the connection");
            if !database_exists(&mut admin, &name).await {
                build_template(&mut admin, settings, &name).await;
            }
            close(admin).await;
            name
        })
        .await
}

async fn build_template(admin: &mut PgConnection, settings: &BootstrapConfig, name: &str) {
    let prefix = format!("{}_template_", settings.admin.database());
    let stale = sqlx::query_scalar!(
        r#"SELECT datname AS "name!" FROM pg_database WHERE starts_with(datname, $1)"#,
        prefix
    )
    .fetch_all(&mut *admin)
    .await
    .expect("list the templates");
    for template in stale {
        let template = identifier(&template);
        execute(
            admin,
            &format!("ALTER DATABASE {template} IS_TEMPLATE false"),
        )
        .await;
        execute(admin, &format!("DROP DATABASE {template} WITH (FORCE)")).await;
    }
    let building = format!("{name}_building");
    execute(admin, &format!("CREATE DATABASE {}", identifier(&building))).await;
    let mut grants = Admin::connect(&settings.admin.with_database(&building))
        .await
        .expect("connect as the administrator");
    grants
        .grant_database()
        .await
        .expect("grant the roles their privileges");
    grants.close().await.expect("close the connection");
    migrate(&settings.owner.with_database(&building), &app::MIGRATIONS)
        .await
        .expect("migrate the template");
    let name = identifier(name);
    execute(
        admin,
        &format!("ALTER DATABASE {} RENAME TO {name}", identifier(&building)),
    )
    .await;
    execute(admin, &format!("ALTER DATABASE {name} IS_TEMPLATE true")).await;
}

async fn database_exists(admin: &mut PgConnection, name: &str) -> bool {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM pg_database WHERE datname = $1) AS "exists!""#,
        name
    )
    .fetch_one(admin)
    .await
    .expect("look up the database")
}

/// A hash of every migration's version and content, which names the template they built.
fn fingerprint(migrations: &Migrator) -> u64 {
    let mut hasher = DefaultHasher::new();
    for migration in migrations.iter() {
        migration.version.hash(&mut hasher);
        migration.checksum.hash(&mut hasher);
    }
    hasher.finish()
}

/// A name no other database or role on the server has, such as `api_test_4120_7`.
fn unique(settings: &BootstrapConfig, kind: &str) -> String {
    format!(
        "{}_{kind}_{}_{}",
        settings.admin.database(),
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

async fn connect(url: &DatabaseUrl) -> PgConnection {
    testing::connect(url)
        .await
        .expect("connect to the test database")
}

/// The access-change signals a test's API sent.
pub struct Signals(sqlx::postgres::PgListener);

impl Signals {
    /// Every signal sent since the last call, as JSON. A signal goes out at commit, before the
    /// API answers, so a query on the listener's connection reads every signal the requests the
    /// test sent caused, without waiting for one that may never come.
    #[expect(
        clippy::disallowed_methods,
        reason = "raw SQL reads what no unit of work may (TEST-05)"
    )]
    pub async fn received(&mut self) -> Vec<Value> {
        sqlx::raw_sql("SELECT 1")
            .execute(&mut self.0)
            .await
            .expect("query the listener's connection");
        let mut received = Vec::new();
        while let Some(notification) = self.0.next_buffered() {
            received.push(serde_json::from_str(notification.payload()).unwrap());
        }
        received
    }

    /// The IDs of the sessions whose ends the signals sent since the last call tell, sorted, once
    /// it has asserted that each of them tells a session's end.
    pub async fn ended_sessions(&mut self) -> Vec<String> {
        let mut ended: Vec<String> = self
            .received()
            .await
            .iter()
            .map(|signal| {
                assert_eq!(signal["kind"], "session_ended", "{signal}");
                signal["session_id"].as_str().unwrap().to_owned()
            })
            .collect();
        ended.sort();
        ended
    }
}

/// The first column of every row `sql` returns, on a connection with `url`.
#[expect(
    clippy::disallowed_methods,
    reason = "raw SQL arranges and reads what no unit of work may (TEST-05)"
)]
async fn reads(url: &DatabaseUrl, sql: &str) -> Vec<String> {
    let mut conn = connect(url).await;
    let values = sqlx::query_scalar(AssertSqlSafe(sql.to_owned()))
        .fetch_all(&mut conn)
        .await
        .map_err(|error| format!("{sql}: {error}"))
        .unwrap();
    close(conn).await;
    values
}

async fn close(conn: PgConnection) {
    conn.close().await.expect("close the connection");
}

#[expect(
    clippy::disallowed_methods,
    reason = "raw SQL arranges and reads what no unit of work may (TEST-05)"
)]
async fn execute(conn: &mut PgConnection, sql: &str) {
    sqlx::raw_sql(AssertSqlSafe(sql.to_owned()))
        .execute(conn)
        .await
        .map_err(|error| format!("{sql}: {error}"))
        .unwrap();
}

fn identifier(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}
