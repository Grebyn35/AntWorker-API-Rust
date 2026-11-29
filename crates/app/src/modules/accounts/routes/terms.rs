//! Reading and accepting the deployment's terms of service (the accounts spec's Routes,
//! ACCOUNTS-032 and ACCOUNTS-033), which an account that must still accept them may call
//! (AUTH-106).

use axum::extract::State;
use platform::{
    authn::Principal,
    db::Database,
    errors::{Problem, RequestError},
    http::{FieldErrors, Json, Routes},
    types::Client,
};
use serde::Deserialize;
use utoipa::ToSchema;
use utoipa_axum::routes;

use crate::modules::accounts::{
    error::AccountsError,
    model::{Terms, TermsVersion, UserTerms},
    service::terms,
};

/// The state of the routes of the terms: the database, and the deployment's terms, or `None`
/// while it names none (ACCOUNTS-031).
#[derive(Clone)]
pub(crate) struct TermsRoutes {
    database: Database,
    terms: Option<Terms>,
}

impl TermsRoutes {
    /// The state of a deployment that names `terms`, or none, on `database`.
    pub(crate) fn new(database: Database, terms: Option<Terms>) -> Self {
        Self { database, terms }
    }
}

/// The routes of the terms, which reading and accepting them need (AUTH-106).
pub(crate) fn terms_routes() -> Routes<TermsRoutes> {
    Routes::new()
        .accepting(routes!(read_terms), &[&RequestError::FeatureDisabled])
        .accepting(
            routes!(accept_terms),
            &[
                &AccountsError::TermsVersionNotCurrent,
                &RequestError::FeatureDisabled,
            ],
        )
}

/// What accepting the terms takes (ACCOUNTS-033).
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct TermsAcceptanceRequest {
    /// The version of the terms that the caller was shown, which must be the one in force.
    #[schema(value_type = TermsVersion)]
    version: String,
}

impl TryFrom<TermsAcceptanceRequest> for TermsVersion {
    type Error = RequestError;

    fn try_from(request: TermsAcceptanceRequest) -> Result<Self, Self::Error> {
        let mut errors = FieldErrors::new();
        let version = errors.check("/version", TermsVersion::parse(&request.version));
        errors.finish(version)
    }
}

/// Reads the deployment's terms of service, and when the caller accepted the version in force.
#[utoipa::path(
    get,
    path = "/v1/users/me/terms",
    tag = "accounts",
    responses(
        (status = 200, description = "The terms, and the caller's acceptance of them.", body = UserTerms),
    )
)]
async fn read_terms(
    State(state): State<TermsRoutes>,
    client: Client,
    principal: Principal,
) -> Result<axum::Json<UserTerms>, Problem<AccountsError>> {
    let answer = terms::read(&state.database, &client, &principal, state.terms.as_ref()).await?;
    Ok(axum::Json(answer))
}

/// Accepts the version of the terms of service in force, which the caller was shown.
#[utoipa::path(
    post,
    path = "/v1/users/me/terms/accept",
    tag = "accounts",
    request_body = TermsAcceptanceRequest,
    responses(
        (status = 200, description = "The terms, with when the caller accepted the version in force.", body = UserTerms),
    )
)]
async fn accept_terms(
    State(state): State<TermsRoutes>,
    client: Client,
    principal: Principal,
    Json(request): Json<TermsAcceptanceRequest>,
) -> Result<axum::Json<UserTerms>, Problem<AccountsError>> {
    let version = TermsVersion::try_from(request).map_err(AccountsError::from)?;
    let answer = terms::accept(
        &state.database,
        &client,
        &principal,
        state.terms.as_ref(),
        version,
    )
    .await?;
    Ok(axum::Json(answer))
}
