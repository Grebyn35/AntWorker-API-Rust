//! The two database roles: `bootstrap` creates them (PLATFORM-002), and `serve` checks the
//! role it connects as (PLATFORM-001).

use std::fmt;

use sqlx::{AssertSqlSafe, ConnectOptions, Connection, PgConnection};

use super::DatabaseUrl;
use crate::{
    blocking::{self, Workers},
    config::{BootstrapConfig, Environment},
    types::Secret,
};

/// The role that runs migrations and owns the tables (DATA-12).
pub(super) const OWNER: &str = "owner";

/// The role that serves every request and runs every job (DATA-12).
pub(super) const APP: &str = "app";

/// The longest a statement of the `app` role may run (DATA-19).
const STATEMENT_TIMEOUT: &str = "30s";

/// The longest the `app` role may leave a transaction idle, which bounds how long a stuck
/// unit of work holds its locks (DATA-19).
const IDLE_IN_TRANSACTION_TIMEOUT: &str = "15s";

/// The default isolation level of the `app` role's transactions, which one keeps unless it sets
/// another, as `Database::for_snapshot_job`'s does (DATA-20). Set on the role, it holds whatever
/// the server or the database defaults to.
const ISOLATION: &str = "read committed";

/// The attributes both roles are created with: they can log in, and hold no power beyond what
/// their grants give them.
const ATTRIBUTES: &str = "LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE NOREPLICATION NOBYPASSRLS";

/// `bootstrap` couldn't finish.
#[derive(Debug, thiserror::Error)]
pub enum BootstrapError {
    /// The URLs name different databases.
    #[error("DATABASE_ADMIN_URL, DATABASE_OWNER_URL and DATABASE_URL must name the same database")]
    DifferentDatabases,
    /// The administrator connection failed.
    #[error("can't connect with DATABASE_ADMIN_URL")]
    Connect(#[source] sqlx::Error),
    /// In production, the server holds another database that a role of the API owns or holds
    /// a privilege on: another deployment's, whose roles a run would take over (ADR-0075).
    #[error(
        "the database server holds {0}, another database of the roles owner and app: a \
         deployment's Postgres server holds its database alone, since every database on it \
         shares the roles"
    )]
    SharedServer(String),
    /// A statement failed, or the connection broke.
    #[error("can't set up the roles and grants")]
    Failed(#[source] sqlx::Error),
    /// The thread that computes a password verifier stopped before it finished.
    #[error("can't compute a password verifier")]
    Verifier(#[source] blocking::Failed),
}

/// Creates or updates the roles `owner` and `app`, then grants them their privileges on the
/// database the URLs name (PLATFORM-002). Running it again leaves the roles, their attributes
/// and settings, and the grants as they are, and sets each role's password to the one in its
/// URL. In production, it first refuses a server that holds another database of the roles
/// (PLATFORM-003); development's server and the tests' each hold several, by design. It computes
/// the roles' password verifiers through `workers`.
pub async fn bootstrap(config: &BootstrapConfig, workers: &Workers) -> Result<(), BootstrapError> {
    let database = config.admin.database();
    if config.owner.database() != database || config.app.database() != database {
        return Err(BootstrapError::DifferentDatabases);
    }
    let mut admin = Admin::connect(&config.admin).await?;
    if config.environment == Environment::Production
        && let Some(other) = admin.other_database().await?
    {
        return Err(BootstrapError::SharedServer(other));
    }
    admin
        .create_roles(&config.owner, &config.app, workers)
        .await?;
    admin.grant_database().await?;
    admin.close().await
}

/// An administrator connection to one database, such as the bundled Postgres superuser or a
/// managed provider's admin role.
pub struct Admin {
    conn: PgConnection,
    database: String,
}

impl Admin {
    /// Connects with an administrator's URL. The connection's statements aren't logged,
    /// because they carry password verifiers (OBS-04).
    #[expect(
        clippy::disallowed_methods,
        reason = "platform::db opens the administrator's connection (DATA-15)"
    )]
    pub async fn connect(url: &DatabaseUrl) -> Result<Self, BootstrapError> {
        let options = url.connect_options().disable_statement_logging();
        let conn = PgConnection::connect_with(&options)
            .await
            .map_err(BootstrapError::Connect)?;
        Ok(Self {
            conn,
            database: url.database().to_owned(),
        })
    }

    /// Creates the roles `owner` and `app` with their attributes, and sets each role's password
    /// to the one in its URL, computing its verifier through `workers`. The `app` role also gets its timeouts (DATA-19) and its isolation
    /// level (DATA-20). An existing role is given `LOGIN` and keeps its other attributes,
    /// because changing some of them takes a superuser, which a managed provider's admin role
    /// isn't; `serve` refuses a role whose attributes are unsafe (PLATFORM-001). Roles belong
    /// to the whole server, not to one database.
    pub async fn create_roles(
        &mut self,
        owner: &DatabaseUrl,
        app: &DatabaseUrl,
        workers: &Workers,
    ) -> Result<(), BootstrapError> {
        self.create_role(OWNER, owner, workers).await?;
        self.create_role(APP, app, workers).await?;
        self.execute(format!(
            "ALTER ROLE {app} SET statement_timeout = {statement};
             ALTER ROLE {app} SET idle_in_transaction_session_timeout = {idle};
             ALTER ROLE {app} SET default_transaction_isolation = {isolation};",
            app = identifier(APP),
            statement = literal(STATEMENT_TIMEOUT),
            idle = literal(IDLE_IN_TRANSACTION_TIMEOUT),
            isolation = literal(ISOLATION),
        ))
        .await
    }

    /// Grants the roles their privileges on the connected database (DATA-19): both may
    /// connect, only `owner` of the two may create objects in the schema `public`, and neither
    /// may create temporary tables. `CREATE` on the schema is revoked from `PUBLIC`, which a
    /// database created by an older Postgres still grants it.
    pub async fn grant_database(&mut self) -> Result<(), BootstrapError> {
        let database = identifier(&self.database);
        self.execute(format!(
            "REVOKE TEMPORARY ON DATABASE {database} FROM PUBLIC;
             GRANT CONNECT ON DATABASE {database} TO {owner}, {app};
             REVOKE CREATE ON SCHEMA public FROM PUBLIC;
             GRANT CREATE ON SCHEMA public TO {owner};",
            owner = identifier(OWNER),
            app = identifier(APP),
        ))
        .await
    }

    /// The first, by name, of the server's other databases that the role `owner` or `app` owns
    /// or holds a privilege on, as `bootstrap`'s grant of `CONNECT` gives each database it ran
    /// on (PLATFORM-003).
    async fn other_database(&mut self) -> Result<Option<String>, BootstrapError> {
        sqlx::query_scalar!(
            r#"SELECT d.datname::text AS "name!"
               FROM pg_database d
               WHERE d.datname <> current_database()
                 AND (d.datdba IN (SELECT oid FROM pg_roles WHERE rolname IN ($1, $2))
                      OR EXISTS (SELECT FROM aclexplode(d.datacl) a
                                 JOIN pg_roles r ON r.oid = a.grantee
                                 WHERE r.rolname IN ($1, $2)))
               ORDER BY d.datname
               LIMIT 1"#,
            OWNER,
            APP,
        )
        .fetch_optional(&mut self.conn)
        .await
        .map_err(BootstrapError::Failed)
    }

    /// Ends the connection.
    pub async fn close(self) -> Result<(), BootstrapError> {
        self.conn.close().await.map_err(BootstrapError::Failed)
    }

    async fn create_role(
        &mut self,
        role: &str,
        url: &DatabaseUrl,
        workers: &Workers,
    ) -> Result<(), BootstrapError> {
        let exists = sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = $1) AS "exists!""#,
            role,
        )
        .fetch_one(&mut self.conn)
        .await
        .map_err(BootstrapError::Failed)?;
        // The password travels as a SCRAM verifier, so the clear text never reaches the
        // server, where statement logging or pg_stat_statements could record it.
        let verifier = verifier(workers, url.password()).await?;
        let attributes = if exists { "LOGIN" } else { ATTRIBUTES };
        let verb = if exists { "ALTER" } else { "CREATE" };
        self.execute(format!(
            "{verb} ROLE {role} {attributes} PASSWORD {password}",
            role = identifier(role),
            password = literal(&verifier),
        ))
        .await
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "role and grant statements take identifiers and a password verifier, which \
                  can't be bind parameters"
    )]
    async fn execute(&mut self, statements: String) -> Result<(), BootstrapError> {
        sqlx::raw_sql(AssertSqlSafe(statements))
            .execute(&mut self.conn)
            .await
            .map_err(BootstrapError::Failed)?;
        Ok(())
    }
}

/// The SCRAM-SHA-256 verifier of `password`. It hashes the password thousands of times, so it
/// runs through `workers` (CODE-05).
async fn verifier(workers: &Workers, password: &Secret<String>) -> Result<String, BootstrapError> {
    let password = password.clone();
    workers
        .run("scram verifier", move || {
            postgres_protocol::password::scram_sha_256(password.expose().as_bytes())
        })
        .await
        .map_err(BootstrapError::Verifier)
}

/// `name` quoted as an SQL identifier.
fn identifier(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// `value` quoted as an SQL string literal.
fn literal(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

/// Why the connected role is unsafe for serving (PLATFORM-001).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoleProblem {
    /// The role isn't `app`, so the grants in the migrations don't apply to it.
    NotApp(String),
    /// The role is a superuser.
    Superuser,
    /// The role can create databases.
    CreatesDatabases,
    /// The role can create roles.
    CreatesRoles,
    /// The role can start replication, which streams every change in the server.
    Replicates,
    /// The role bypasses row-level security.
    BypassesRowSecurity,
    /// The role owns an object in any database of the server, or a database or tablespace.
    OwnsObjects,
    /// The role belongs to another role, and may hold that role's privileges.
    MemberOfRoles,
}

impl fmt::Display for RoleProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotApp(role) => write!(f, "it is {role}, not {APP}"),
            Self::Superuser => f.write_str("it is a superuser"),
            Self::CreatesDatabases => f.write_str("it can create databases"),
            Self::CreatesRoles => f.write_str("it can create roles"),
            Self::Replicates => f.write_str("it can start replication"),
            Self::BypassesRowSecurity => f.write_str("it bypasses row-level security"),
            Self::OwnsObjects => f.write_str("it owns objects"),
            Self::MemberOfRoles => f.write_str("it belongs to other roles"),
        }
    }
}

/// Every problem with the role the connection uses. An empty list means the role is the
/// `app` role that `bootstrap` creates.
pub(super) async fn check_role(conn: &mut PgConnection) -> Result<Vec<RoleProblem>, sqlx::Error> {
    let role = sqlx::query!(
        r#"
        SELECT
            r.rolname AS "name!",
            r.rolsuper AS "superuser!",
            r.rolcreatedb AS "creates_databases!",
            r.rolcreaterole AS "creates_roles!",
            r.rolreplication AS "replicates!",
            r.rolbypassrls AS "bypasses_row_security!",
            EXISTS (
                SELECT 1 FROM pg_shdepend d
                WHERE d.refclassid = 'pg_authid'::regclass
                  AND d.refobjid = r.oid
                  AND d.deptype = 'o'
            ) AS "owns_objects!",
            EXISTS (SELECT 1 FROM pg_auth_members m WHERE m.member = r.oid) AS "member_of_roles!"
        FROM pg_roles r
        WHERE r.rolname = current_user
        "#
    )
    .fetch_one(conn)
    .await?;
    let checks = [
        (role.name != APP, RoleProblem::NotApp(role.name.clone())),
        (role.superuser, RoleProblem::Superuser),
        (role.creates_databases, RoleProblem::CreatesDatabases),
        (role.creates_roles, RoleProblem::CreatesRoles),
        (role.replicates, RoleProblem::Replicates),
        (role.bypasses_row_security, RoleProblem::BypassesRowSecurity),
        (role.owns_objects, RoleProblem::OwnsObjects),
        (role.member_of_roles, RoleProblem::MemberOfRoles),
    ];
    Ok(checks
        .into_iter()
        .filter_map(|(failed, problem)| failed.then_some(problem))
        .collect())
}

/// The name of the role the connection uses.
pub(super) async fn current_role(conn: &mut PgConnection) -> Result<String, sqlx::Error> {
    sqlx::query_scalar!(r#"SELECT current_user AS "role!""#)
        .fetch_one(conn)
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sec_20_a_role_statement_s_identifiers_and_literals_are_quoted_with_their_quotes_doubled() {
        assert_eq!(identifier(r#"we"ird"#), r#""we""ird""#);
        assert_eq!(literal("it's"), "'it''s'");
    }
}
