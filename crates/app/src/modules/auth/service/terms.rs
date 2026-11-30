//! The deployment's terms of service, where `auth` meets them: the version that a registration
//! names, the acceptance that it stores, and what a session's answer says of an acceptance that
//! is due (AUTH-107, AUTH-108, the auth spec's "Terms of service").
// part: workspace_setup
//! A reset that gives an account with no identity its first way in names a version too (AUTH-109).
// end part: workspace_setup

use platform::{authn::AuditScope, db::UnitOfWork, types::UserId};

use super::Auth;
use crate::modules::{
    accounts::{self, TermsVersion},
    auth::error::AuthError,
};

impl Auth {
    /// Refuses a registration that names `named` as the version of the terms of service that its
    /// user was shown, unless it is the version in force, or none while the deployment names no
    /// terms (AUTH-107).
    // part: workspace_setup
    /// It refuses alike a reset that gives an account with no identity its first way in (AUTH-109).
    // end part: workspace_setup
    pub(super) fn names_terms_in_force(
        &self,
        named: Option<&TermsVersion>,
    ) -> Result<(), AuthError> {
        if named == self.settings.terms.as_ref() {
            Ok(())
        } else {
            Err(AuthError::TermsVersionNotCurrent)
        }
    }

    /// Stores `user_id`'s acceptance of the version of the terms of service in force, which the
    /// request named, with its entry in the log that `scope` names, `user_id`'s own, while the
    /// deployment names its terms: the account that a registration just created (AUTH-107,
    /// ACCOUNTS-037).
    // part: workspace_setup
    /// Or the account with no identity to which a reset just gave its first way in (AUTH-109).
    // end part: workspace_setup
    pub(super) async fn accept_terms_in_force(
        &self,
        uow: &mut UnitOfWork,
        scope: AuditScope,
        user_id: UserId,
    ) -> Result<(), AuthError> {
        if let Some(version) = &self.settings.terms {
            accounts::accept_terms(uow, scope, user_id, version).await?;
        }
        Ok(())
    }

    /// Whether an acceptance of the terms of service is due from `user_id`'s account, as `uow`
    /// reads it: while the deployment names its terms, and the account hasn't accepted the
    /// version in force (AUTH-108).
    pub(super) async fn terms_acceptance_due(
        &self,
        uow: &mut UnitOfWork,
        user_id: UserId,
    ) -> Result<bool, AuthError> {
        match &self.settings.terms {
            Some(version) => Ok(!accounts::accepted_terms(uow, user_id, version).await?),
            None => Ok(false),
        }
    }
}
