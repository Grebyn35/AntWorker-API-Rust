//! Resetting a forgotten password with a code sent to the account's address, and changing the
//! password with the current one (AUTH-034 to AUTH-041, AUTH-098, the auth spec's "Password reset" and
//! "Changing the password").
// part: workspace_setup
//! A reset that gives an account with no identity its first way in names the terms of service in
//! force (AUTH-109).
// end part: workspace_setup

use platform::{
    authn::{AuditScope, Principal},
    db::UnitOfWork,
    errors::{Internal, RequestError},
    jobs::JobScope,
    rate_limit::{self, Checked, LimitError, RateLimits},
    types::{Client, EmailAddress, UserId},
};

use super::{
    Auth, buckets, hash, hash_in,
    sessions::end_sessions,
    verification::{CODE_KIND, code_input},
};
// part: workspace_setup
use crate::modules::accounts::TermsVersion;
// end part: workspace_setup
use crate::modules::{
    accounts::{self, Address},
    audit::{self as audit_log, Entry},
    auth::{
        audit,
        emails::PasswordChangedEmail,
        error::AuthError,
        jobs::SendCode,
        metrics,
        model::{FactorProof, Password, Purpose, ResetCode, Session, Tokens},
        repo::{
            self,
            codes::{self, StoredCode},
        },
    },
};

/// A confirmation of a reset, in domain types (AUTH-037).
pub(crate) struct ResetConfirmation {
    pub(crate) email: EmailAddress,
    pub(crate) code: ResetCode,
    pub(crate) password: Password,
    /// The second factor's code, which an account with an authenticator app gives (AUTH-098).
    pub(crate) proof: Option<FactorProof>,
    // part: workspace_setup
    /// The version of the terms of service that the confirmation names, which a reset of an
    /// account with no identity compares with the version in force (AUTH-109).
    pub(crate) terms: Option<TermsVersion>,
    // end part: workspace_setup
}

/// A change of the signed-in user's password, in domain types (AUTH-040).
pub(crate) struct PasswordChange {
    pub(crate) current: Password,
    pub(crate) password: Password,
    /// The second factor's code, which an account with an authenticator app gives (AUTH-065).
    pub(crate) proof: Option<FactorProof>,
}

impl Auth {
    /// Asks for a reset of the password of the account that holds `email`: enqueues the job that
    /// issues its reset code and sends it, or the same job for no one when no account holds the
    /// address, so the request does the same work either way (AUTH-034, AUTH-035, SEC-05).
    pub(crate) async fn request_reset(
        &self,
        limits: &RateLimits,
        client: &Client,
        email: EmailAddress,
    ) -> Result<(), AuthError> {
        if !self.mail.is_on() {
            return Err(RequestError::FeatureDisabled.into());
        }
        let checked = limits
            .check(buckets::RESET_EMAIL, email.as_str().as_bytes())
            .await?;
        let mut uow = self.database.begin(client, None).await?;
        // Held, so that a deletion of the account deletes the job, or leaves no account to
        // enqueue it for (DATA-23).
        let user_id = accounts::find_by_email_for_key_share(&mut uow, &email).await?;
        #[expect(
            clippy::disallowed_methods,
            reason = "a reset enqueues its code's job for the account its address names (PLATFORM-013)"
        )]
        let scope = JobScope::attempt(user_id);
        uow.enqueue_email(
            scope,
            &SendCode {
                purpose: Purpose::PasswordReset,
                email: None,
            },
            &checked,
        )
        .await?;
        uow.commit().await?;
        Ok(())
    }

    /// Resets the password of the account that holds the confirmation's address with its reset
    /// code (AUTH-037, AUTH-038), once the confirmation has counted in the bucket of the address
    /// from the client's (AUTH-039), and counts how it ended in `auth.password_resets`.
    pub(crate) async fn confirm_reset(
        &self,
        limits: &RateLimits,
        client: &Client,
        confirmation: ResetConfirmation,
    ) -> Result<(), AuthError> {
        if !self.mail.is_on() {
            return Err(RequestError::FeatureDisabled.into());
        }
        let result = self.reset(limits, client, confirmation).await;
        let outcome = match &result {
            Ok(()) => Some(metrics::PasswordReset::Reset),
            Err(AuthError::InvalidResetCode) => Some(metrics::PasswordReset::InvalidResetCode),
            Err(AuthError::Limit(LimitError::RateLimited)) => {
                Some(metrics::PasswordReset::RateLimited)
            }
            Err(_) => None,
        };
        if let Some(outcome) = outcome {
            metrics::reset(outcome);
        }
        result
    }

    async fn reset(
        &self,
        limits: &RateLimits,
        client: &Client,
        confirmation: ResetConfirmation,
    ) -> Result<(), AuthError> {
        let email = confirmation.email.as_str().as_bytes();
        // A zero byte, which no email address holds, ends the email in the key.
        let from_address = [email, &[0], &rate_limit::address(client.ip)].concat();
        let checked = limits.check(buckets::RESET_CHECK, &from_address).await?;
        // Hashed before anything is read, so the confirmation costs the same hash whatever it
        // finds (AUTH-038).
        let password_hash = hash(&self.workers, confirmation.password).await?;
        if confirmation.proof.is_some() {
            self.count_reset_factor(limits, client, &confirmation.email, &confirmation.code)
                .await?;
        }
        let mut uow = self.database.begin(client, None).await?;
        // Read without a lock, so a wrong code waits for no other confirmation's lock, and read
        // for an address that no account holds too, so the two run the same reads (SEC-05).
        let (user_id, matched) = self
            .read_reset_code(&mut uow, &confirmation.email, &confirmation.code)
            .await?;
        let Some(user_id) = user_id else {
            return Err(AuthError::InvalidResetCode);
        };
        // Locked once the code matched, and read again under the lock.
        let held = if matched {
            Some(
                self.held_reset_code(&mut uow, user_id, &confirmation.code)
                    .await?,
            )
        } else {
            None
        };
        let scope = AuditScope::attempt(user_id);
        #[expect(
            clippy::disallowed_methods,
            reason = "a reset enqueues its emails for the account whose code it checked (PLATFORM-013)"
        )]
        let job_scope = JobScope::attempt(Some(user_id));
        let Some((address, Some(code))) = held else {
            // A failed reset of an existing account is a security failure, which commits before
            // the answer (ARCH-11). An account that a deletion took before the record has no log
            // left to hold it, and the confirmation answers as for an address that no account
            // holds.
            let entry = Entry::new(audit::PASSWORD_RESET_FAILED, audit::USER, user_id.uuid());
            if audit_log::record_unless_log_gone(&mut uow, scope, entry).await? {
                uow.commit().await?;
            }
            return Err(AuthError::InvalidResetCode);
        };
        // part: workspace_setup
        // An account with no identity, as the setup subcommand creates one, gets its first way in
        // from the reset, which so names the terms in force, as a registration does. It is read
        // once the user's row is held, so a reset that held it first has committed the password
        // it set. A refusal rolls back, and leaves the reset codes to the confirmation sent again
        // (AUTH-109).
        let first_way_in = !repo::has_identity(&mut uow, user_id).await?;
        if first_way_in {
            self.names_terms_in_force(confirmation.terms.as_ref())?;
        }
        // end part: workspace_setup
        // The app's code, or a recovery code, of an account with an app, once the reset code
        // matched, so whoever reads the mailbox alone resets nothing; a refusal leaves the reset
        // codes as they were (ADR-0136).
        let mut uow = self
            .check_reset_factor(
                uow,
                user_id,
                (&address.email, job_scope, &checked),
                confirmation.proof.as_ref(),
            )
            .await?;
        // The job of another request's code deletes the codes that expired, holding no turn of
        // the user's, so a code that expired while the check ran may be gone: the reset then
        // rolls back whole, the second factor's check with it (AUTH-098).
        if !codes::claim(&mut uow, user_id, code).await? {
            return Err(AuthError::InvalidResetCode);
        }
        codes::delete_resets(&mut uow, user_id).await?;
        let identity = repo::set_password(&mut uow, user_id, &password_hash).await?;
        // No challenge issued for the password before completes a sign-in (AUTH-069).
        repo::second_factors::delete_challenges(&mut uow, user_id).await?;
        let ended = repo::delete_sessions(&mut uow, user_id).await?;
        end_sessions(&mut uow, scope, user_id, &ended).await?;
        if !address.verified {
            accounts::verify_email(&mut uow, user_id).await?;
            audit_log::record(
                &mut uow,
                scope,
                Entry::new(audit::EMAIL_VERIFIED, audit::USER, user_id.uuid()),
            )
            .await?;
        }
        audit_log::record(
            &mut uow,
            scope,
            Entry::new(audit::PASSWORD_RESET, audit::IDENTITY, identity),
        )
        .await?;
        // part: workspace_setup
        if first_way_in {
            self.accept_terms_in_force(&mut uow, scope, user_id).await?;
        }
        // end part: workspace_setup
        self.tell_password_changed(&mut uow, job_scope, address.email, &checked)
            .await?;
        uow.commit().await?;
        Ok(())
    }

    /// Counts a confirmation's check of a second factor, which it gives, once its reset code
    /// matched, in the bucket of the user it names: a read before the unit of work opens, in one
    /// of its own that writes nothing, finds the user and whether the code matches, so a reset
    /// code that doesn't match counts in no user's bucket, and whoever knows the address alone
    /// fills none (AUTH-061, AUTH-098, ARCH-11).
    async fn count_reset_factor(
        &self,
        limits: &RateLimits,
        client: &Client,
        email: &EmailAddress,
        code: &ResetCode,
    ) -> Result<(), AuthError> {
        let mut read = self.database.begin(client, None).await?;
        let (user_id, matched) = self.read_reset_code(&mut read, email, code).await?;
        drop(read);
        match user_id.filter(|_| matched) {
            Some(user_id) => self.count_reset_check(limits, user_id).await,
            None => Ok(()),
        }
    }

    /// The account that holds `email`, if one does, and whether `code` is one of its reset codes
    /// that last, read without a lock. For an address that no account holds, the same
    /// statements run, the codes' for no account, and the same keyed hash, the nil user's
    /// (SEC-05).
    async fn read_reset_code(
        &self,
        uow: &mut UnitOfWork,
        email: &EmailAddress,
        code: &ResetCode,
    ) -> Result<(Option<UserId>, bool), AuthError> {
        let user_id = accounts::find_by_email(uow, email).await?;
        let stored = codes::resets(uow, user_id).await?;
        // `email` is the account's address, as its index found it, which a code's keyed hash
        // covers. No code is stored for the nil user, whose ID `uuidv7()` never gives (DATA-08).
        let hashed_for = user_id.unwrap_or(UserId::from_uuid(uuid::Uuid::nil()));
        let matched =
            self.matching(hashed_for, email, code, &stored).is_some() && user_id.is_some();
        Ok((user_id, matched))
    }

    /// `user_id`'s address, with their row locked `FOR NO KEY UPDATE` for the rest of the unit
    /// of work, as a deletion of the account locks it first, so the two take turns (DATA-20), and
    /// the ID of their reset code that lasts and is `code`, read again under the lock, since a
    /// confirmation that held the row first may have claimed the code; or `InvalidResetCode` once
    /// the account is gone.
    async fn held_reset_code(
        &self,
        uow: &mut UnitOfWork,
        user_id: UserId,
        code: &ResetCode,
    ) -> Result<(Address, Option<uuid::Uuid>), AuthError> {
        let Some(address) = accounts::address_for_update(uow, user_id).await? else {
            return Err(AuthError::InvalidResetCode);
        };
        let stored = codes::find(uow, user_id, Purpose::PasswordReset).await?;
        let matched = self.matching(user_id, &address.email, code, &stored);
        Ok((address, matched))
    }

    /// The ID of the reset code among `stored`, `user_id`'s, that lasts and is `code`, sent to
    /// `address`, their address, if any (AUTH-037, AUTH-038). A unit of work claims it by deleting
    /// it, so it resets nothing again: a row only one unit of work deletes.
    fn matching(
        &self,
        user_id: UserId,
        address: &EmailAddress,
        code: &ResetCode,
        stored: &[StoredCode],
    ) -> Option<uuid::Uuid> {
        // One keyed hash, however many codes are stored, compared with each in constant time, so
        // the time doesn't tell which matched.
        let tag = self.key.tag(CODE_KIND, &code_input(user_id, address, code));
        let mut matched = None;
        for stored in stored {
            if tag.is(&stored.hash) && !stored.expired {
                matched = Some(stored.id);
            }
        }
        matched
    }

    /// Changes the caller's password, once their current one has passed the one check of a
    /// signed-in user's password (AUTH-040, AUTH-022), ending their other sessions at the turn at
    /// ending their sessions that the check took, so a request that ended this one's session first
    /// leaves it 401.
    pub(crate) async fn change_password(
        &self,
        limits: &RateLimits,
        client: &Client,
        principal: &Principal,
        change: PasswordChange,
    ) -> Result<(Session, Tokens), AuthError> {
        let user_id = principal.user_id();
        self.count_signed_in_check(limits, principal, change.proof.as_ref())
            .await?;
        // The check takes the user's turn, so a change that came first has set its hash, which
        // this check reads (AUTH-022, DATA-20).
        let (uow, address, matches, hashing, checked) = self
            .check_password(limits, client, principal, change.current)
            .await?;
        // The new password's hash right after a check that passed, in the turn at hashing that
        // the check took before the unit of work opened. The turn goes before anything is
        // written: a wrong password's record, a second factor's step, and the change (AUTH-093).
        let password_hash = if matches {
            let hash = hash_in(hashing, change.password).await?;
            Some(hash)
        } else {
            drop(hashing);
            None
        };
        let Some(password_hash) = password_hash else {
            return Err(self.wrong_password(uow, principal).await?);
        };
        let mut uow = self
            .check_signed_in_factor(uow, principal, (change.proof.as_ref(), &checked))
            .await?;
        // The identity before any session, as a sign-in locks them, so the two never deadlock
        // (the auth spec's "A user's sessions").
        let identity = repo::set_password(&mut uow, user_id, &password_hash).await?;
        // No challenge issued for the password before completes a sign-in (AUTH-069).
        repo::second_factors::delete_challenges(&mut uow, user_id).await?;
        // The request proved the password, as a re-authentication does; its session, read after
        // the turn, may have ended meanwhile.
        let (session, tokens) = self.proved(&mut uow, principal).await?;
        let ended = repo::delete_other_sessions(&mut uow, user_id, principal.session_id()).await?;
        end_sessions(&mut uow, principal.audit_scope(), user_id, &ended).await?;
        audit_log::record(
            &mut uow,
            principal.audit_scope(),
            Entry::new(audit::PASSWORD_CHANGED, audit::IDENTITY, identity),
        )
        .await?;
        self.tell_password_changed(&mut uow, principal.job_scope(), address.email, &checked)
            .await?;
        let session = self.answer(&mut uow, session).await?;
        uow.commit().await?;
        Ok((session, tokens))
    }

    /// Enqueues in `uow` the email that tells `to` its account's password changed, while email is
    /// on, with the proof that a per-action limit counted the change (AUTH-041, SEC-13).
    async fn tell_password_changed(
        &self,
        uow: &mut UnitOfWork,
        scope: JobScope,
        to: EmailAddress,
        checked: &Checked,
    ) -> Result<(), Internal> {
        if !self.mail.is_on() {
            return Ok(());
        }
        let email = PasswordChangedEmail { to }.render()?;
        self.mail.send(uow, scope, email, checked).await
    }
}
