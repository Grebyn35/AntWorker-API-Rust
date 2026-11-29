//! The SQL of `terms_acceptances`: each version of the terms of service that a user accepted
//! (ACCOUNTS-033).

use platform::{
    db::UnitOfWork,
    errors::Internal,
    types::{Timestamp, UserId},
};

use crate::modules::accounts::model::{ExportedAcceptance, TermsVersion};

/// When the user `user` accepted `version`, or `None` while they haven't, through the unique
/// index of `(user_id, version)`, filtered by the user's own ID (DATA-16).
pub(in crate::modules::accounts) async fn accepted_at(
    uow: &mut UnitOfWork,
    user: UserId,
    version: &TermsVersion,
) -> Result<Option<Timestamp>, Internal> {
    let accepted = sqlx::query_scalar!(
        "SELECT created_at FROM terms_acceptances WHERE user_id = $1 AND version = $2",
        user.uuid(),
        version.as_str(),
    )
    .fetch_optional(uow.executor())
    .await?;
    Ok(accepted.map(Timestamp::from_database))
}

/// Inserts the user `user`'s acceptance of `version`, unless the unique `(user_id, version)`
/// holds one, which waits for a unit of work that inserted it and hasn't ended: whether this one
/// inserted it (the accounts spec's "Terms of service").
pub(in crate::modules::accounts) async fn accept(
    uow: &mut UnitOfWork,
    user: UserId,
    version: &TermsVersion,
) -> Result<bool, Internal> {
    let inserted = sqlx::query_scalar!(
        "INSERT INTO terms_acceptances (user_id, version) VALUES ($1, $2)
        ON CONFLICT ON CONSTRAINT terms_acceptances_user_id_version_key DO NOTHING
        RETURNING id",
        user.uuid(),
        version.as_str(),
    )
    .fetch_optional(uow.executor())
    .await?;
    Ok(inserted.is_some())
}

/// Each version that the user `user` accepted, the oldest acceptance first, as their export holds
/// them (ACCOUNTS-034).
pub(in crate::modules::accounts) async fn exported(
    uow: &mut UnitOfWork,
    user: UserId,
) -> Result<Vec<ExportedAcceptance>, Internal> {
    let rows = sqlx::query!(
        "SELECT version, created_at FROM terms_acceptances WHERE user_id = $1
        ORDER BY created_at, id",
        user.uuid(),
    )
    .fetch_all(uow.executor())
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| ExportedAcceptance {
            version: TermsVersion::from_stored(row.version),
            created_at: Timestamp::from_database(row.created_at),
        })
        .collect())
}
