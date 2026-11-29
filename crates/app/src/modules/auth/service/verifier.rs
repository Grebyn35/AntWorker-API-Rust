//! The verifier of access tokens, which `platform::authn` asks to prove each protected request's
//! principal, and whether its account must still prove its email address, accept the terms of
//! service or set up a second factor (AUTH-009, AUTH-018, AUTH-025, AUTH-106, AUTH-070).
// part: files
//! It also proves the principal of a signed URL's session (AUTH-020).
// end part: files

use std::{collections::HashSet, sync::Arc};

use platform::{
    authn::{BoxFuture, Principal, SessionVerifier, Unverified, Verified},
    db::UnitOfWork,
    errors::Internal,
    hashing::sha256,
    types::{Client, SessionId, UserId},
};

use super::Auth;
use crate::modules::auth::repo;

/// Proves the principal of an access token for `platform::authn` (AUTH-009).
pub(crate) struct Verifier(pub(crate) Arc<Auth>);

impl SessionVerifier for Verifier {
    fn verify<'a>(
        &'a self,
        token: &'a str,
        client: &'a Client,
    ) -> BoxFuture<'a, Result<Verified, Unverified>> {
        Box::pin(async move {
            let mut uow = self
                .0
                .database
                .begin(client, None)
                .await
                .map_err(Unverified::Failed)?;
            let found = repo::by_access_token(&mut uow, &sha256(token.as_bytes()))
                .await
                .map_err(Unverified::Failed)?
                .ok_or(Unverified::Unknown)?;
            if found.expired {
                return Err(Unverified::Expired);
            }
            #[expect(
                clippy::disallowed_methods,
                reason = "auth builds the principal of a verified session (the auth spec)"
            )]
            let principal = Principal::new(found.user_id, found.id);
            self.0.verified(&mut uow, principal).await
        })
    }

    // part: files
    fn session<'a>(
        &'a self,
        session: SessionId,
        until: time::OffsetDateTime,
        client: &'a Client,
    ) -> BoxFuture<'a, Result<Verified, Unverified>> {
        Box::pin(async move {
            let mut uow = self
                .0
                .database
                .begin(client, None)
                .await
                .map_err(Unverified::Failed)?;
            let (user_id, passed) = repo::lasting_session(&mut uow, session, until)
                .await
                .map_err(Unverified::Failed)?
                .ok_or(Unverified::Unknown)?;
            if passed {
                return Err(Unverified::Expired);
            }
            #[expect(
                clippy::disallowed_methods,
                reason = "auth builds the principal of a session that lasts (the auth spec)"
            )]
            let principal = Principal::new(user_id, session);
            self.0.verified(&mut uow, principal).await
        })
    }
    // end part: files

    fn lasting<'a>(
        &'a self,
        uow: &'a mut UnitOfWork,
        principals: &'a [Principal],
    ) -> BoxFuture<'a, Result<HashSet<SessionId>, Internal>> {
        Box::pin(async move {
            let sessions: Vec<(UserId, SessionId)> = principals
                .iter()
                .map(|principal| (principal.user_id(), principal.session_id()))
                .collect();
            Ok(repo::lasting(uow, &sessions).await?.into_iter().collect())
        })
    }
}

impl Auth {
    /// What a verified session proves: `principal`, and whether its account must still prove its
    /// email address, accept the terms or set up a second factor, which the account's rows say as
    /// `uow` reads them, so a proof, an acceptance or an app counts from the next request on
    /// (AUTH-025, AUTH-106, AUTH-070). An account that
    /// a deletion took since its session was read proves none with email on, when `required`
    /// finds it gone, and with email off its session proves its principal.
    async fn verified(
        &self,
        uow: &mut UnitOfWork,
        principal: Principal,
    ) -> Result<Verified, Unverified> {
        let required = self
            .required(uow, principal.user_id())
            .await
            .map_err(Unverified::Failed)?
            .ok_or(Unverified::Unknown)?;
        Ok(Verified {
            principal,
            email_verification_required: required.email_verification,
            terms_acceptance_required: required.terms_acceptance,
            second_factor_setup_required: required.second_factor_setup,
        })
    }
}
