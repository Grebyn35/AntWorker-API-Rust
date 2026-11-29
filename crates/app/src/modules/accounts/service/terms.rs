//! The deployment's terms of service: what `auth` reads of a user's acceptance as it
//! authenticates each request, and reading and accepting them (the accounts spec's "Terms of
//! service").

use platform::{
    authn::Principal,
    db::{Database, UnitOfWork},
    errors::{Internal, RequestError},
    types::{Client, UserId},
};

use crate::modules::{
    accounts::{
        audit::{self, TermsAcceptance},
        error::AccountsError,
        model::{Terms, TermsVersion, UserTerms},
        repo,
    },
    audit::{self as log, Entry},
};

/// Whether `user_id` accepted `version` of the terms, which `auth` reads as it authenticates each
/// request of theirs, in the read that does so, while the deployment names its terms. Callers
/// pass the ID of the user whose session the read proves (AUTH-106, DATA-16).
pub(crate) async fn accepted_terms(
    uow: &mut UnitOfWork,
    user_id: UserId,
    version: &TermsVersion,
) -> Result<bool, Internal> {
    Ok(repo::terms::accepted_at(uow, user_id, version)
        .await?
        .is_some())
}

/// The deployment's `terms`, and the caller's acceptance of the version in force, in a unit of
/// work of its own, or 503 while the deployment names none (ACCOUNTS-032, OPS-04).
pub(crate) async fn read(
    database: &Database,
    client: &Client,
    principal: &Principal,
    terms: Option<&Terms>,
) -> Result<UserTerms, AccountsError> {
    let terms = terms.ok_or(RequestError::FeatureDisabled)?;
    let mut uow = database.begin(client, Some(principal)).await?;
    answer(&mut uow, principal, terms).await
}

/// Stores the caller's acceptance of `version`, when it is the version of the deployment's
/// `terms` in force, unless they accepted it already, with the entry that records it in their own
/// log, and answers the terms as [`read`] does, or 503 while the deployment names none
/// (ACCOUNTS-033).
pub(crate) async fn accept(
    database: &Database,
    client: &Client,
    principal: &Principal,
    terms: Option<&Terms>,
    version: TermsVersion,
) -> Result<UserTerms, AccountsError> {
    let terms = terms.ok_or(RequestError::FeatureDisabled)?;
    if &version != terms.version() {
        return Err(AccountsError::TermsVersionNotCurrent);
    }
    let mut uow = database.begin(client, Some(principal)).await?;
    let user = principal.user_id();
    // An acceptance of the version that another unit of work inserted waits for it, and inserts
    // nothing once it commits; one that a deletion of the account left without the user's row
    // fails on its foreign key, which the pipeline answers 401 (PLATFORM-097).
    if repo::terms::accept(&mut uow, user, &version).await? {
        let entry = Entry::detailed(
            audit::TERMS_ACCEPTED,
            audit::USER,
            user.uuid(),
            TermsAcceptance { version },
        );
        log::record(&mut uow, principal.audit_scope(), entry).await?;
    }
    let answer = answer(&mut uow, principal, terms).await?;
    uow.commit().await?;
    Ok(answer)
}

/// `terms`, with when the caller accepted the version in force, as `uow` reads it.
async fn answer(
    uow: &mut UnitOfWork,
    principal: &Principal,
    terms: &Terms,
) -> Result<UserTerms, AccountsError> {
    let accepted_at = repo::terms::accepted_at(uow, principal.user_id(), terms.version()).await?;
    Ok(UserTerms {
        version: terms.version().clone(),
        url: terms.url().to_owned(),
        accepted_at,
    })
}
