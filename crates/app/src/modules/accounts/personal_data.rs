//! The personal data contract of `users`, of the user's exports and of their acceptances of the
//! terms of service (ADR-0031), which a deletion runs last: it enqueues the email that tells the
//! account's address it is deleted, locks the user's row `FOR UPDATE`, then deletes it, waiting
//! at most a millisecond for a lock (ACCOUNTS-016), which the foreign keys carry to every row that
//! still names them, their exports' and their acceptances' among them (the accounts spec's
//! "Deleting an account").
//! An export holds the user's record, and their acceptances of the terms of service (the accounts
//! spec's "What an export holds", ACCOUNTS-038).

use platform::{
    authn::{BoxFuture, Erasure},
    db::UnitOfWork,
    errors::Internal,
    mail::Mail,
    personal_data::{Column, ErasureError, ExportArchive, PersonalData},
};

use super::{
    emails,
    repo::{self, NO_WAIT},
};

/// The contract, with what sends the deletion's email.
pub(crate) struct Contract {
    mail: Mail,
}

impl Contract {
    /// The contract, sending its email through `mail`.
    pub(crate) fn new(mail: Mail) -> Self {
        Self { mail }
    }
}

impl PersonalData for Contract {
    fn columns(&self) -> &'static [Column] {
        const COLUMNS: &[Column] = &[
            Column::new("users", "email"),
            Column::new("users", "name"),
            Column::new("exports", "user_id"),
            Column::new("export_chunks", "bytes"),
            Column::new("terms_acceptances", "user_id"),
        ];
        COLUMNS
    }

    fn export<'a>(
        &'a self,
        uow: &'a mut UnitOfWork,
        export: &'a mut ExportArchive,
    ) -> BoxFuture<'a, Result<(), Internal>> {
        Box::pin(async move {
            let profile = repo::exported(uow, export.user()).await?;
            export
                .whole(uow, "accounts/profile.json", &[profile])
                .await?;
            let acceptances = repo::terms::exported(uow, export.user()).await?;
            export
                .whole(uow, "accounts/terms_acceptances.json", &acceptances)
                .await
        })
    }

    fn erase<'a>(
        &'a self,
        uow: &'a mut UnitOfWork,
        erasure: &'a Erasure,
    ) -> BoxFuture<'a, Result<(), ErasureError>> {
        Box::pin(async move {
            let user = erasure.user_id();
            let current = repo::profile(uow, user)
                .await?
                .ok_or_else(|| Internal::new("the user whom the erasure names doesn't exist"))?;
            let email = emails::Deleted {
                to: current.profile.email,
                by_operator: erasure.by_operator(),
            }
            .render()?;
            #[expect(
                clippy::disallowed_methods,
                reason = "the deletion's email runs for no one, once the user is erased (the accounts spec)"
            )]
            let scope = erasure.erased_job_scope();
            self.mail
                .send(uow, scope, email, &erasure.checked())
                .await?;
            // The deletion holds the row since its first step, so the lock finds it.
            if !repo::lock(uow, user).await? {
                return Err(
                    Internal::new("the user whose row the deletion holds doesn't exist").into(),
                );
            }
            // An operation that held the row for a row of its own that names the user, such as
            // an export's request, has committed by now, with the job it enqueued for them,
            // which `platform`'s contract ran too early to see (DATA-23).
            platform::jobs::forget_user(uow, user).await?;
            uow.wait_for_locks_at_most(NO_WAIT).await?;
            repo::delete(uow, user).await?;
            Ok(uow.wait_for_locks_as_before().await?)
        })
    }
}
