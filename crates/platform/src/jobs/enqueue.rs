//! What a unit of work does to the queue: enqueuing a job, with a `Checked`, the proof that an
//! email may be sent, for one whose run sends an email (SEC-13), and deleting the jobs of a
//! workspace or a user that it deletes (DATA-23).

use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
};

use super::{Job, JobScope};
use crate::{
    db::UnitOfWork,
    errors::{Held, Internal},
    rate_limit::Checked,
    telemetry,
    types::{UserId, WorkspaceId},
};

/// The kinds of the jobs whose run sends an email, which [`Jobs::queued_email`] registered, shared
/// by a database's units of work and the registry that it fills (PLATFORM-113, ADR-0272).
///
/// [`Jobs::queued_email`]: super::Jobs::queued_email
#[derive(Clone, Default)]
pub(crate) struct EmailKinds(Arc<Mutex<HashSet<&'static str>>>);

impl EmailKinds {
    /// Records `kind` as the kind of a job whose run sends an email.
    pub(crate) fn insert(&self, kind: &'static str) {
        self.kinds().insert(kind);
    }

    /// Whether `kind` is the kind of a job whose run sends an email.
    fn holds(&self, kind: &str) -> bool {
        self.kinds().contains(kind)
    }

    /// The kinds. A lock that a panic poisoned still holds whole kinds, since an insert only
    /// adds one, so its data is taken as it is.
    fn kinds(&self) -> std::sync::MutexGuard<'_, HashSet<&'static str>> {
        self.0.lock().held()
    }
}

impl UnitOfWork {
    /// Enqueues `job` to run for `scope` once the unit of work commits, and never if it rolls
    /// back (PLATFORM-012), with the trace context of the current span, which its run links to
    /// (OBS-07). A job whose run sends an email goes through [`UnitOfWork::enqueue_email`]: a job of
    /// a kind that a registry built on this unit of work's database registered with
    /// `Jobs::queued_email` is refused, as an internal error, and enqueues nothing, since its
    /// handler would send with a proof that no enqueue took, whatever payload type declares the
    /// kind (PLATFORM-113, SEC-13).
    pub async fn enqueue<J: Job>(&mut self, scope: JobScope, job: &J) -> Result<(), Internal> {
        if self.email_kinds().holds(J::KIND) {
            return Err(Internal::new(
                "a job whose run sends an email is enqueued through enqueue_email",
            ));
        }
        self.insert(J::KIND, scope, serde_json::to_value(job)).await
    }

    /// Enqueues `job`, whose run sends an email, as [`UnitOfWork::enqueue`] enqueues a job, given a
    /// [`Checked`], the proof that the email may be sent, which the action that enqueues it holds;
    /// the dispatcher gives each of its runs one of its own, to send with (SEC-13, ADR-0272).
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
