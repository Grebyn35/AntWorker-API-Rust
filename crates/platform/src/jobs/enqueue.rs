//! What a unit of work does to the queue: enqueuing a job, with the proof that a per-action limit
//! counted the request for one whose run sends an email (SEC-13), and deleting the jobs of a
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
    /// (OBS-07). A job whose run sends an email goes through [`UnitOfWork::enqueue_email`].
    pub async fn enqueue<J: Job>(&mut self, scope: JobScope, job: &J) -> Result<(), Internal> {
        self.insert(J::KIND, scope, serde_json::to_value(job)).await
    }

    /// Enqueues `job`, whose run sends an email, as [`UnitOfWork::enqueue`] enqueues a job, given
    /// the proof that a per-action limit counted the request, so that the job sends no email that
    /// no bucket counted; the dispatcher gives each of its runs a proof of its own, to send with
    /// (SEC-13, ADR-0272).
    pub async fn enqueue_email<J: Job<Checked>>(
        &mut self,
        scope: JobScope,
        job: &J,
        _checked: &Checked,
    ) -> Result<(), Internal> {
        self.insert(J::KIND, scope, serde_json::to_value(job)).await
    }

    /// Inserts the row of a job of `kind` for `scope`, with `payload`.
    async fn insert(
        &mut self,
        kind: &str,
        scope: JobScope,
        payload: serde_json::Result<serde_json::Value>,
    ) -> Result<(), Internal> {
        let payload = payload.map_err(Internal::new)?;
        let traceparent = telemetry::traceparent(&tracing::Span::current());
        sqlx::query!(
            "INSERT INTO jobs (kind, payload, user_id, workspace_id, traceparent)
            VALUES ($1, $2, $3, $4, $5)",
            kind,
            payload,
            scope.user().map(UserId::uuid),
            scope.workspace().map(WorkspaceId::uuid),
            traceparent,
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
