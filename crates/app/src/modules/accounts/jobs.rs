//! The jobs of `accounts` (OPS-09), owned by `accounts`:
//! - `accounts.export`, enqueued by an export's request for its user, builds the export's archive
//!   in one unit of work, touching `exports`, `export_entries` and `export_chunks`,
//!   and every table that a personal data contract exports from or writes, then enqueues its
//!   email and publishes its event (ACCOUNTS-023). A second run finds the export ready, and
//!   changes nothing.
//! - `accounts.expire_exports`, every hour, makes failed each export still pending a day after its
//!   request, publishing `export.failed` to its user, and deletes the expired exports of
//!   every user, with what their foreign keys delete, touching `exports` and `events`
//!   (ACCOUNTS-027). It spans every user by nature, so it selects exports by their state and
//!   expiry alone, which DATA-16 exempts, and review checks: `exports` has no `workspace_id`, so
//!   `check-tenancy` checks none of its queries. Scheduled maintenance isn't audited (DATA-22). A
//!   second run finds nothing more to change or delete.
// part: files
//! - `accounts.copy_picture`, enqueued by a registration through a provider for its new user,
//!   reads `avatars`, and, when they have no avatar, fetches the picture that the provider gave
//!   for them, outside any transaction, and makes it their avatar in one unit of work, touching
//!   `users`, `avatars`, `audit_entries` and `events`, and reading `workspace_memberships`
//!   through `access` (ACCOUNTS-028). A second run finds the avatar, fetches nothing, and changes
//!   nothing (ACCOUNTS-030).
// end part: files

use std::time::Duration;

use platform::{
    db::Database,
    errors::Internal,
    jobs::{Duplicate, Job, JobContext, Jobs},
    rate_limit::Checked,
};
use serde::{Deserialize, Serialize};

use super::{events as published, service::exports::Exports};
// part: files
use super::service::avatar::Avatars;
// end part: files

/// How often the expired exports are deleted.
const EXPIRE_INTERVAL: Duration = Duration::from_secs(3_600);

/// How long one run of the expiry may take.
const EXPIRE_TIME_LIMIT: Duration = Duration::from_secs(300);

/// The most exports one transaction of the expiry changes or deletes.
const BATCH: i64 = 1_000;

/// How long after its request an export still pending is past being built, in hours: every
/// attempt of its job, and every wait between them, ends within hours (PLATFORM-014).
const PENDING_HOURS: i32 = 24;

/// The payload of `accounts.export`: the export whose archive it builds.
#[derive(Serialize, Deserialize)]
pub(super) struct Build {
    pub(super) export_id: uuid::Uuid,
}

/// A job whose run sends an email, that the export is ready, which a request enqueues once a
/// per-action limit counted it (SEC-13).
impl Job<Checked> for Build {
    const KIND: &'static str = "accounts.export";
}

// part: files
/// The payload of `accounts.copy_picture`: the address of the picture that a provider gave for
/// the user it runs for.
#[derive(Serialize, Deserialize)]
pub(super) struct CopyPicture {
    pub(super) url: String,
}

impl Job for CopyPicture {
    const KIND: &'static str = "accounts.copy_picture";
    /// Fewer than a job's 10: the account does without the picture sooner (ACCOUNTS-029).
    const MOST_ATTEMPTS: u32 = 5;
}

impl Avatars {
    /// Registers the job that copies a provider's picture.
    pub(crate) fn register(&self, jobs: &mut Jobs) -> Result<(), Duplicate> {
        let avatars = self.clone();
        jobs.queued(move |context: JobContext, job: CopyPicture| {
            let avatars = avatars.clone();
            async move {
                let last = context.attempt() >= CopyPicture::MOST_ATTEMPTS;
                avatars.copy(&context, &job.url, last).await
            }
        })
    }
}
// end part: files

impl Exports {
    /// Registers the export's job and the expiry.
    pub(crate) fn register(&self, jobs: &mut Jobs) -> Result<(), Duplicate> {
        let exports = self.clone();
        jobs.queued_email(move |context: JobContext, job: Build, checked| {
            let exports = exports.clone();
            async move {
                let last = context.attempt() >= Build::MOST_ATTEMPTS;
                exports
                    .build(&context, (job.export_id, &checked), last)
                    .await
            }
        })?;
        let database = self.database.clone();
        jobs.periodic(
            "accounts.expire_exports",
            EXPIRE_INTERVAL,
            EXPIRE_TIME_LIMIT,
            move |context| {
                let database = database.clone();
                async move { expire(&database, &context).await }
            },
        )
    }
}

/// Makes failed each export still pending a day after its request, then deletes the expired
/// exports of every user, a batch at a time each, with their documents and every other row of
/// theirs that their foreign keys delete.
async fn expire(database: &Database, context: &JobContext) -> Result<(), Internal> {
    loop {
        let mut uow = database.for_job(context).await?;
        let failed = sqlx::query!(
            "UPDATE exports SET state = 'failed'
            WHERE state = 'pending' AND id IN (
                SELECT id FROM exports
                WHERE state = 'pending' AND created_at <= now() - make_interval(hours => $1)
                LIMIT $2
            )
            RETURNING id, user_id",
            PENDING_HOURS,
            BATCH,
        )
        .fetch_all(uow.executor())
        .await?;
        for export in &failed {
            let payload = published::ExportChanged {
                export_id: export.id,
            };
            let user = platform::types::UserId::from_uuid(export.user_id);
            uow.publish_to_user(&published::EXPORT_FAILED, user, &payload)
                .await?;
        }
        uow.commit().await?;
        // A batch shorter than its limit, as when a job built one of its exports meanwhile, ends
        // the loop; the next run takes any left.
        if failed.len() < usize::try_from(BATCH).unwrap_or(usize::MAX) {
            break;
        }
    }
    loop {
        let mut uow = database.for_job(context).await?;
        let deleted = sqlx::query!(
            "DELETE FROM exports WHERE id IN (
                SELECT id FROM exports WHERE expires_at <= now() LIMIT $1
            )",
            BATCH,
        )
        .execute(uow.executor())
        .await?
        .rows_affected();
        uow.commit().await?;
        if deleted < BATCH.unsigned_abs() {
            return Ok(());
        }
    }
}
