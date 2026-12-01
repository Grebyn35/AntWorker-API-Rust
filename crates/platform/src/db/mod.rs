//! The database: the connection pool, the unit of work, and the `bootstrap` and `migrate`
//! tasks.
//!
//! The pool and its connections stay inside this module. Code outside it runs queries through
//! a [`UnitOfWork`] (DATA-15). The one exception is the test support, which gets raw
//! connections from `testing`, compiled only with the `test-support` feature.
#![expect(
    clippy::disallowed_types,
    reason = "this module owns the pool, its connections and its transactions (DATA-15)"
)]

mod budgets;
mod listener;
mod migrations;
mod queue;
mod roles;
mod spans;
#[cfg(feature = "test-support")]
pub mod testing;
mod url;

use std::time::Duration;

use sqlx::{
    PgConnection, PgPool, Postgres, Transaction,
    migrate::Migrator,
    postgres::{PgConnectOptions, PgPoolOptions},
};

pub(crate) use listener::{ConnectionState, Listener, Received};
pub use migrations::{MigrateError, SchemaProblem, Versions, migrate};
pub(crate) use queue::{ClaimedJob, ClaimedSchedule};
pub use roles::{Admin, BootstrapError, RoleProblem, bootstrap};
pub use url::{DatabaseUrl, InvalidDatabaseUrl};

use serde::{Serialize, de::DeserializeOwned};
use tracing::Instrument;

use crate::{
    authn::Principal,
    errors::{Internal, PlatformError, RequestError},
    events,
    idempotency::{self, Claimed, IdempotencyKey, Outcome},
    jobs::JobContext,
    types::{Client, UserId},
};

/// How long a claim waits for the record of a key that another unit of work holds and hasn't
/// committed (PLATFORM-036).
const CLAIM_WAITS_AT_MOST: Duration = Duration::from_secs(1);

/// The SQLSTATE of a lock that `lock_timeout` stopped waiting for.
const LOCK_NOT_AVAILABLE: &str = "55P03";

/// How long an operation waits for a free connection before it fails.
pub(crate) const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);

/// The API's connection pool, as the role `app`. A value exists only once the startup checks
/// have passed, so a server never runs against an unsafe role, or against a schema that lacks
/// one of its migrations or holds an edited one.
#[derive(Clone)]
pub struct Database {
    pool: PgPool,
    options: PgConnectOptions,
}

/// `serve` can't use the database.
#[derive(Debug, thiserror::Error)]
pub enum ConnectError {
    /// The connection failed.
    #[error("can't connect with DATABASE_URL")]
    Connect(#[source] sqlx::Error),
    /// A query of the startup checks failed.
    #[error("can't run the startup checks")]
    Check(#[source] sqlx::Error),
    /// The role isn't safe to serve as (PLATFORM-001).
    #[error("DATABASE_URL connects as a role that can't serve: {}", describe(.0))]
    UnsafeRole(Vec<RoleProblem>),
    /// The schema doesn't match this release (PLATFORM-030).
    #[error(transparent)]
    Schema(#[from] SchemaProblem),
}

fn describe(problems: &[RoleProblem]) -> String {
    let problems: Vec<String> = problems.iter().map(RoleProblem::to_string).collect();
    problems.join("; ")
}

impl Database {
    /// Connects as the role `app`, with up to `max_connections` connections. It refuses a role
    /// with more power than `app` needs (PLATFORM-001), and a schema that lacks a migration in
    /// `migrations` or holds one with different content (PLATFORM-030). It never applies
    /// migrations.
    pub async fn connect(
        url: &DatabaseUrl,
        max_connections: u32,
        migrations: &Migrator,
    ) -> Result<Self, ConnectError> {
        let options = url.connect_options();
        let pool = PgPoolOptions::new()
            .max_connections(max_connections)
            .acquire_timeout(ACQUIRE_TIMEOUT)
            .connect_with(options.clone())
            .await
            .map_err(ConnectError::Connect)?;
        let mut conn = pool.acquire().await.map_err(ConnectError::Connect)?;
        let problems = roles::check_role(&mut conn)
            .await
            .map_err(ConnectError::Check)?;
        if !problems.is_empty() {
            return Err(ConnectError::UnsafeRole(problems));
        }
        migrations::check_schema(&mut conn, migrations).await?;
        Ok(Self { pool, options })
    }

    /// The most connections the instance opens: the pool's, plus the one of its own on which the
    /// hub listens and readiness checks the database (OPS-18).
    pub fn connections(&self) -> u32 {
        self.pool.options().get_max_connections().saturating_add(1)
    }

    /// Opens a unit of work for a request from `client`, whose audit entries record it
    /// (AUDIT-003), and of `principal`, when a session proved the request's caller: the events
    /// it publishes then name that user as their publisher, whose streams alone read the
    /// request's trace ID in their frames (PLATFORM-095).
    pub async fn begin(
        &self,
        client: &Client,
        principal: Option<&Principal>,
    ) -> Result<UnitOfWork, Internal> {
        self.open(Some(client.clone()), principal.map(Principal::user_id))
            .await
    }

    /// Opens a unit of work for a job's run, from its `JobContext`, which outside the tests only
    /// the dispatcher and the scheduler build. Its queries filter by the context's scope
    /// (PLATFORM-013), and its audit entries record no client.
    pub async fn for_job(&self, _context: &JobContext) -> Result<UnitOfWork, Internal> {
        self.unattributed().await
    }

    /// Opens a unit of work for the run of an export's job, under `REPEATABLE READ`, which its
    /// first statement sets, so that each statement after it reads the rows as they were at the
    /// first of them, whatever commits meanwhile: its archive then holds every module's data as of
    /// one moment (PLATFORM-085, DATA-20). The caller's first statement locks the export's row, so
    /// that its writes of that row, and its inserts that name no user, meet no serialization
    /// failure. An insert that names a user, whose foreign key reads the user's row, meets one when
    /// another unit of work that locked that row `FOR UPDATE` and then changed it, as a rename of
    /// the user does, committed after the first statement: the run then fails (DATA-20).
    pub async fn for_snapshot_job(&self, context: &JobContext) -> Result<UnitOfWork, Internal> {
        let mut uow = self.for_job(context).await?;
        // The transaction's first statement, as Postgres requires of its isolation level.
        sqlx::query!("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
            .execute(uow.executor())
            .await?;
        uow.snapshot = true;
        Ok(uow)
    }

    /// Opens a unit of work for a subcommand that an operator runs, such as
    /// `remove-second-factor`, which acts for no request and no job, so its audit entries record
    /// no client (ARCH-14). Only such a subcommand opens one; clippy bans it elsewhere.
    pub async fn for_operator(&self) -> Result<UnitOfWork, Internal> {
        self.unattributed().await
    }

    /// Opens a unit of work for `platform`'s own mechanisms, such as the hub's reads, which act
    /// for no request and no job, and whose audit entries record no client.
    pub(crate) async fn unattributed(&self) -> Result<UnitOfWork, Internal> {
        self.open(None, None).await
    }

    /// Opens a unit of work of `client` and `publisher`, with its span, which begins before the
    /// wait for a pooled connection (PLATFORM-104). A caller that stops waiting leaves no
    /// transaction open on the connection (PLATFORM-107): sqlx counts the transaction before it
    /// waits for Postgres's answer to the `BEGIN`, so it rolls back one that is dropped there.
    async fn open(
        &self,
        client: Option<Client>,
        publisher: Option<UserId>,
    ) -> Result<UnitOfWork, Internal> {
        let span = self.transaction();
        #[expect(
            clippy::disallowed_methods,
            reason = "the unit of work opens the only transaction (DATA-15)"
        )]
        let tx = self.pool.begin().await?;
        Ok(UnitOfWork {
            tx,
            client,
            publisher,
            claimed: None,
            published: Vec::new(),
            ordered: false,
            ran: false,
            snapshot: false,
            _span: span,
        })
    }

    /// Adds one request to the rate-limit bucket keyed by `key_hash`, in one statement that
    /// commits at once, and returns the window's count and how long until the window ends. A
    /// window that has ended starts again with this request, all by the database's clock
    /// (PLATFORM-011, PLATFORM-055).
    pub(crate) async fn count(
        &self,
        key_hash: &[u8; 32],
        window: Duration,
    ) -> Result<(u32, Duration), Internal> {
        let row = sqlx::query!(
            r#"INSERT INTO rate_limit_buckets AS bucket (key_hash, count, window_started_at)
            VALUES ($1, 1, now())
            ON CONFLICT (key_hash) DO UPDATE SET
                count = CASE
                    WHEN bucket.window_started_at + make_interval(secs => $2) <= now() THEN 1
                    ELSE LEAST(bucket.count, 2147483646) + 1
                END,
                window_started_at = CASE
                    WHEN bucket.window_started_at + make_interval(secs => $2) <= now() THEN now()
                    ELSE bucket.window_started_at
                END
            RETURNING
                count,
                extract(epoch FROM window_started_at + make_interval(secs => $2) - now())::float8
                    AS "resets_in!""#,
            key_hash.as_slice(),
            window.as_secs_f64(),
        )
        .fetch_one(&self.pool)
        .instrument(self.statement("INSERT rate_limit_buckets"))
        .await?;
        let count = u32::try_from(row.count).unwrap_or(u32::MAX);
        let resets_in = Duration::try_from_secs_f64(row.resets_in.max(0.0)).unwrap_or(window);
        Ok((count, resets_in))
    }
}

/// One database transaction, holding every write of one operation (ADR-0001, ARCH-11). Dropping it
/// without [`UnitOfWork::commit`] rolls the transaction back.
pub struct UnitOfWork {
    tx: Transaction<'static, Postgres>,
    client: Option<Client>,
    publisher: Option<UserId>,
    claimed: Option<(UserId, String)>,
    published: Vec<uuid::Uuid>,
    ordered: bool,
    /// Whether a statement ran on the connection that [`UnitOfWork::executor`] gives, since
    /// the unit of work opened, or since the authorization that opened it.
    ran: bool,
    /// Whether [`Database::for_snapshot_job`] opened the unit of work.
    snapshot: bool,
    /// The transaction's span, if it opened inside a span, which ends when the unit of work has
    /// committed or is dropped (PLATFORM-104).
    _span: tracing::Span,
}

impl UnitOfWork {
    /// The client of the request that opened the unit of work, or `None` for a job's.
    pub fn client(&self) -> Option<&Client> {
        self.client.as_ref()
    }

    /// The user whose `Principal` opened the unit of work, the publisher of its events, or
    /// `None` when none did, as for a job's (PLATFORM-095).
    pub(crate) fn publisher(&self) -> Option<UserId> {
        self.publisher
    }

    /// The connection to run this unit of work's queries on, inside its transaction:
    /// `sqlx::query!(...).fetch_one(uow.executor())`.
    pub fn executor(&mut self) -> &mut PgConnection {
        self.ran = true;
        &mut self.tx
    }

    /// Lets a claim of an idempotency key follow the statements that authorized the caller,
    /// which the proof that opens a route's unit of work ran in it (PLATFORM-036).
    pub(crate) fn authorized(&mut self) {
        self.ran = false;
    }

    /// Whether the unit of work reads under `REPEATABLE READ`, as an export's job does, so that
    /// it publishes no workspace event (PLATFORM-085).
    pub(crate) fn reads_one_snapshot(&self) -> bool {
        self.snapshot
    }

    /// Commits every write the unit of work holds. A unit of work that claimed an idempotency
    /// key commits through [`UnitOfWork::commit_with`] instead, so its key keeps its result.
    pub async fn commit(self) -> Result<(), Internal> {
        if self.claimed.is_some() {
            return Err(Internal::new(
                "a unit of work that claimed an idempotency key committed without its result",
            ));
        }
        self.finish().await
    }

    /// Records that the unit of work published the event `id`, which its commit positions.
    pub(crate) fn published(&mut self, id: uuid::Uuid) {
        self.published.push(id);
    }

    /// Bounds how long each of the unit of work's statements from now on waits for a lock, until
    /// [`UnitOfWork::wait_for_locks_as_before`], for an operation that answers rather than wait
    /// longer, such as a claim of a key in flight, or the last step of an account's deletion. A statement that gives up fails with Postgres's
    /// `lock_not_available`, which [`is_lock_timeout`] tells (the platform spec's "Unit of
    /// work").
    pub async fn wait_for_locks_at_most(&mut self, at_most: Duration) -> Result<(), Internal> {
        let milliseconds = format!("{}ms", at_most.as_millis().max(1));
        sqlx::query_scalar!("SELECT set_config('lock_timeout', $1, true)", milliseconds)
            .fetch_one(&mut *self.tx)
            .await?;
        Ok(())
    }

    /// Lets the unit of work's statements wait for a lock as long as they did before
    /// [`UnitOfWork::wait_for_locks_at_most`].
    pub async fn wait_for_locks_as_before(&mut self) -> Result<(), Internal> {
        sqlx::query!("SET LOCAL lock_timeout TO DEFAULT")
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }

    /// Makes the unit of work commit in the order of the commits that publish events, as one
    /// that publishes does, so each event's snapshot tells whether it committed after this unit
    /// of work: an operation that adds a membership asks for it (SEC-19).
    pub fn order_with_events(&mut self) {
        self.ordered = true;
    }

    /// Takes the lock of the commits that publish, if the unit of work published or asked for
    /// it, positions the events it published, as its last statements, then commits
    /// (PLATFORM-028).
    async fn finish(mut self) -> Result<(), Internal> {
        let published = std::mem::take(&mut self.published);
        if self.ordered || !published.is_empty() {
            sqlx::query!("SELECT pg_advisory_xact_lock($1)", events::POSITION_LOCK)
                .execute(&mut *self.tx)
                .await?;
        }
        if !published.is_empty() {
            position(&mut self.tx, &published).await?;
        }
        Ok(self.tx.commit().await?)
    }

    /// Claims `key` for `user`, as the unit of work's first statement after the authorization
    /// that opened it, if one did, so the key's record commits or rolls back with the operation
    /// (PLATFORM-036): a claim that follows another statement that [`UnitOfWork::executor`]
    /// ran fails as an internal error, with or without a key. With no key, or no operation
    /// committed under it in the last 24 hours, the operation runs. The result of the one that
    /// committed with the same fingerprint answers instead, and another fingerprint is refused
    /// with 422. A record that another unit of work holds and hasn't committed is waited on for
    /// at most a second, then refused with 409.
    pub async fn claim<T: DeserializeOwned>(
        &mut self,
        user: UserId,
        key: Option<&IdempotencyKey>,
    ) -> Result<Claimed<T>, PlatformError> {
        if self.ran {
            return Err(Internal::new(
                "an idempotency key was claimed after another statement of its unit of work",
            )
            .into());
        }
        let Some(key) = key else {
            return Ok(Claimed::Fresh);
        };
        self.wait_for_locks_at_most(CLAIM_WAITS_AT_MOST).await?;
        let inserted = sqlx::query_scalar!(
            r#"INSERT INTO idempotency_records AS record (user_id, key, fingerprint)
            VALUES ($1, $2, $3)
            ON CONFLICT ON CONSTRAINT idempotency_records_user_id_key_key DO UPDATE
                SET fingerprint = EXCLUDED.fingerprint, result = NULL, created_at = now()
                WHERE record.created_at <= now() - interval '24 hours'
            RETURNING true AS "inserted!""#,
            user.uuid(),
            key.key(),
            key.fingerprint().as_slice(),
        )
        .fetch_optional(&mut *self.tx)
        .await;
        let inserted = match inserted {
            Ok(row) => row.is_some(),
            Err(error) if is_lock_timeout(&error) => {
                idempotency::count(Outcome::InFlight);
                return Err(RequestError::IdempotencyKeyInFlight.into());
            }
            Err(error) => return Err(Internal::from(error).into()),
        };
        self.wait_for_locks_as_before().await?;
        if inserted {
            idempotency::count(Outcome::New);
            self.claimed = Some((user, key.key().to_owned()));
            return Ok(Claimed::Fresh);
        }
        let record = sqlx::query!(
            "SELECT fingerprint, result FROM idempotency_records WHERE user_id = $1 AND key = $2",
            user.uuid(),
            key.key(),
        )
        .fetch_one(&mut *self.tx)
        .await
        .map_err(Internal::from)?;
        if record.fingerprint.as_slice() != key.fingerprint().as_slice() {
            idempotency::count(Outcome::Reused);
            return Err(RequestError::IdempotencyKeyReused.into());
        }
        let result = record
            .result
            .ok_or_else(|| Internal::new("a committed idempotency record has no result"))?;
        // The decoding error's text may quote the result, so the failure names none of it.
        let result = serde_json::from_value(result).map_err(|_| {
            Internal::new("a committed idempotency record's result doesn't read as its type")
        })?;
        idempotency::count(Outcome::Replayed);
        Ok(Claimed::Replay(result))
    }

    /// Commits every write the unit of work holds, with `result` kept under the idempotency key
    /// it claimed, if any, in the same transaction, so a committed operation always has its
    /// result (PLATFORM-036).
    pub async fn commit_with<T: Serialize>(mut self, result: &T) -> Result<(), Internal> {
        if let Some((user, key)) = self.claimed.take() {
            let result = serde_json::to_value(result).map_err(Internal::new)?;
            sqlx::query!(
                "UPDATE idempotency_records SET result = $3 WHERE user_id = $1 AND key = $2",
                user.uuid(),
                key,
                result,
            )
            .execute(&mut *self.tx)
            .await?;
        }
        self.finish().await
    }
}

/// Gives the events `published` the next positions of `events_position_seq`, in the order they
/// were published, with `created_at` the time it does, `xact` the unit of work's transaction and
/// `snapshot` the transactions that have committed by then, and notifies the hubs on `events` with the last of them. It runs under the
/// lock that every commit that publishes, or adds a membership, takes, in a statement of its own
/// after the lock's, so its snapshot sees every commit before it; Postgres releases the lock once
/// the commit is visible, so positions follow the order of the commits (PLATFORM-028), and the
/// snapshot holds every membership that committed before the event (SEC-19). The rows were
/// inserted before, with their foreign-key checks, so the statement waits on no row while it
/// holds the lock.
async fn position(tx: &mut PgConnection, published: &[uuid::Uuid]) -> Result<(), Internal> {
    sqlx::query!(
        "WITH ordered AS (SELECT id FROM events WHERE id = ANY($1) ORDER BY id),
        positioned AS (SELECT id, nextval('events_position_seq') AS position FROM ordered),
        updated AS (
            UPDATE events SET
                position = positioned.position,
                xact = pg_current_xact_id(),
                snapshot = pg_current_snapshot(),
                created_at = clock_timestamp()
            FROM positioned
            WHERE events.id = positioned.id
            RETURNING events.position
        )
        SELECT pg_notify($2, max(position)::text) FROM updated",
        published,
        events::EVENTS_CHANNEL,
    )
    .execute(tx)
    .await?;
    Ok(())
}

/// Whether `error` is a wait that `lock_timeout` ended, as one that
/// [`UnitOfWork::wait_for_locks_at_most`] bounds.
pub fn is_lock_timeout(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(sqlx::error::DatabaseError::code)
        .is_some_and(|code| code == LOCK_NOT_AVAILABLE)
}
