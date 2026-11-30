//! The deployment's terms of service, where `auth` meets them: the version that a registration
//! names, the acceptance that it stores, and what a session's answer says of an acceptance that
//! is due (AUTH-107, AUTH-108, the auth spec's "Terms of service").

use platform::{authn::Principal, db::UnitOfWork, types::UserId};

use super::Auth;
use crate::modules::{
    accounts::{self, TermsVersion},
    auth::error::AuthError,
};

impl Auth {
    /// Refuses a registration that names `named` as the version of the terms of service that its
    /// user was shown, unless it is the version in force, or none while the deployment names no
    /// terms (AUTH-107).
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

    /// Stores the acceptance, by the account that `principal`'s registration just created, of the
    /// version of the terms of service in force, which the registration named, while the
    /// deployment names its terms (AUTH-107, ACCOUNTS-037).
    pub(super) async fn accept_terms_in_force(
        &self,
        uow: &mut UnitOfWork,
        principal: &Principal,
    ) -> Result<(), AuthError> {
        if let Some(version) = &self.settings.terms {
            accounts::accept_terms(uow, principal, version).await?;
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
