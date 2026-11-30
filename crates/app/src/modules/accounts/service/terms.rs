//! A user's acceptances of the deployment's terms of service: what `auth` stores as a
//! registration creates an account, and reads for each answer that holds a session but a
//! registration's, and reading and accepting the terms (the accounts spec's "Terms of service").
// part: workspace_setup
//! `auth` stores one too as a reset gives an account with no identity its first way in (AUTH-109).
// end part: workspace_setup

use platform::{
    authn::{AuditScope, Principal},
    db::{Database, UnitOfWork},
    errors::RequestError,
    types::{Client, UserId},
};

use crate::modules::{
    accounts::{
        audit::{self, TermsAcceptance},
        error::AccountsError,
        events as published,
        model::{Terms, TermsVersion, UserTerms},
        repo,
    },
    audit::{self as log, Entry},
};

/// Whether `user_id` accepted `version` of the terms, which `auth` reads for each answer that
/// holds a session but a registration's, while the deployment names its terms (AUTH-108).
/// Callers pass the ID of the user whose session the answer holds (DATA-16).
pub(crate) async fn accepted_terms(
    uow: &mut UnitOfWork,
    user_id: UserId,
    version: &TermsVersion,
) -> Result<bool, AccountsError> {
    Ok(repo::terms::accepted_at(uow, user_id, version)
        .await?
        .is_some())
}

/// Stores `user`'s acceptance of `version` of the terms, unless they accepted it already, with
/// the entry that records it in the log that `scope` names, `user`'s own, and the event that
/// tells their own streams (ACCOUNTS-037). `auth` calls it as a registration creates the
/// account, in the registration's unit of work (AUTH-107).
// part: workspace_setup
/// It calls it too as a reset sets the first password of an account that the setup subcommand
/// created, in the reset's unit of work, with the account's own log and no actor (AUTH-109).
// end part: workspace_setup
pub(crate) async fn accept_terms(
    uow: &mut UnitOfWork,
    scope: AuditScope,
    user: UserId,
    version: &TermsVersion,
) -> Result<(), AccountsError> {
    // An acceptance of the version that another unit of work inserted waits for it, and inserts
    // nothing once it commits; one that a deletion of the account left without the user's row
    // fails on its foreign key, which the pipeline answers 401 (PLATFORM-097).
    if !repo::terms::accept(uow, user, version).await? {
        return Ok(());
    }
    let details = TermsAcceptance {
        version: version.clone(),
    };
    let entry = Entry::detailed(audit::TERMS_ACCEPTED, audit::USER, user.uuid(), details);
    log::record(uow, scope, entry).await?;
    let payload = published::TermsAccepted {
        version: version.clone(),
    };
    uow.publish_to_user(&published::TERMS_ACCEPTED, user, &payload)
        .await?;
    Ok(())
}

/// The deployment's `terms`, and the caller's acceptance of the version in force, in a unit of
/// work of its own, or 503 while the deployment names none (ACCOUNTS-036, OPS-04).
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

/// Stores the caller's acceptance of `version`, as [`accept_terms`] stores one, and answers the
/// terms as [`read`] does, or 409 when `version` isn't the version of the deployment's `terms` in
/// force, or 503 while the deployment names none (ACCOUNTS-037).
pub(crate) async fn accept(
    database: &Database,
    client: &Client,
    principal: &Principal,
    terms: Option<&Terms>,
    version: &TermsVersion,
) -> Result<UserTerms, AccountsError> {
    let terms = terms.ok_or(RequestError::FeatureDisabled)?;
    if version != terms.version() {
        return Err(AccountsError::TermsVersionNotCurrent);
    }
    let mut uow = database.begin(client, Some(principal)).await?;
    accept_terms(
        &mut uow,
        principal.audit_scope(),
        principal.user_id(),
        version,
    )
    .await?;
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
