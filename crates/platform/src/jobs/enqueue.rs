//! What a unit of work does to the queue: enqueuing a job, with a `Checked`, the proof that an
//! email may be sent, for one whose run sends an email (SEC-13), and deleting the jobs of a
//! workspace or a user that it deletes (DATA-23).

use super::{Job, JobScope};
use crate::{
    db::UnitOfWork,
    errors::Internal,
    rate_limit::Checked,
    telemetry,
    types::{UserId, WorkspaceId},
};

impl UnitOfWork {
    /// Enqueues `job` to run for `scope` once the unit of work commits, and never if it rolls
    /// back (PLATFORM-012), with the trace context of the current span, which its run links to
    /// (OBS-07). Its `may_send` is false, since its enqueue took no [`Checked`], so a job of a
    /// kind that `Jobs::queued_email` registered, which `enqueue` takes when another payload type
    /// declares the kind as a `Job`, gets no proof from the dispatcher, and moves to the
    /// dead-letter state at its first run (PLATFORM-114, SEC-13).
    pub async fn enqueue<J: Job>(&mut self, scope: JobScope, job: &J) -> Result<(), Internal> {
        self.insert(J::KIND, scope, serde_json::to_value(job), false)
            .await
    }

    /// Enqueues `job`, whose run sends an email, as [`UnitOfWork::enqueue`] enqueues a job, given a
    /// [`Checked`], the proof that the email may be sent, which the action that enqueues it holds.
    /// Its `may_send` is true, for which the dispatcher gives each of its runs a `Checked` of its
    /// own, to send with (PLATFORM-114, SEC-13, ADR-0273).
    pub async fn enqueue_email<J: Job<Checked>>(
        &mut self,
        scope: JobScope,
        job: &J,
        _checked: &Checked,
    ) -> Result<(), Internal> {
        self.insert(J::KIND, scope, serde_json::to_value(job), true)
            .await
    }

    /// Inserts the row of a job of `kind` for `scope`, with `payload`, and `may_send`, whether its
    /// enqueue took a [`Checked`].
    async fn insert(
        &mut self,
        kind: &str,
        scope: JobScope,
        payload: serde_json::Result<serde_json::Value>,
        may_send: bool,
    ) -> Result<(), Internal> {
        let payload = payload.map_err(Internal::new)?;
        let traceparent = telemetry::traceparent(&tracing::Span::current());
        sqlx::query!(
            "INSERT INTO jobs (kind, payload, user_id, workspace_id, traceparent, may_send)
            VALUES ($1, $2, $3, $4, $5, $6)",
            kind,
            payload,
            scope.user().map(UserId::uuid),
            scope.workspace().map(WorkspaceId::uuid),
            traceparent,
            may_send,
        )
        .execute(self.executor())
        .await?;
        Ok(())
    }
}

/// Deletes the jobs enqueued for `workspace`, which the unit of work deletes, so none runs for a
/// workspace that is gone. A job records its workspace without a foreign key (DATA-05, DATA-23).
/// A run in flight goes on, and its outcome changes nothing, as a stale run's doesn't.
pub async fn forget_workspace(
    uow: &mut UnitOfWork,
    workspace: WorkspaceId,
) -> Result<(), Internal> {
    sqlx::query!("DELETE FROM jobs WHERE workspace_id = $1", workspace.uuid())
        .execute(uow.executor())
        .await?;
    Ok(())
}

/// Deletes the jobs enqueued for `user`, whose account the unit of work deletes (DATA-23).
/// `platform`'s contract runs it, and the deletion's last step runs it again once it holds the
/// user's row against every insert that names them: an operation that committed a job for the
/// user while the deletion waited for it then leaves none behind.
pub async fn forget_user(uow: &mut UnitOfWork, user: UserId) -> Result<(), Internal> {
    sqlx::query!("DELETE FROM jobs WHERE user_id = $1", user.uuid())
        .execute(uow.executor())
        .await?;
    Ok(())
}
