//! A superadmin's routes on the deployment's workspaces: listing every one, creating one,
//! transferring any, and deleting any (the workspaces spec's "A superadmin's routes").

use axum::{extract::State, http::StatusCode};
use platform::{
    authz::AuthorizeSuperadmin,
    errors::{Problem, RequestError},
    http::{FieldErrors, Idempotent, Json, PathIds, Query, ResourceResponse, Routes},
    idempotency::IdempotencyKey,
    lists::{Cursor, Limit, List, Page, Search},
    mail::Mail,
    types::{EmailAddress, WorkspaceId},
};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::routes;

use crate::modules::workspaces::{
    error::WorkspacesError,
    model::{Workspace, WorkspaceName, WorkspaceOverview},
    service::superadmin as service,
};

/// A superadmin's routes, which take the deployment's emails as their state, through which a
/// transfer tells the owner before (WORKSPACES-034).
pub(crate) fn superadmin_routes() -> Routes<Mail> {
    Routes::new()
        .superadmin(routes!(every), &[])
        .superadmin(routes!(create_own), &[])
        .superadmin(
            routes!(delete_any),
            &[
                &RequestError::ReauthenticationRequired,
                &WorkspacesError::NotFound,
            ],
        )
        .superadmin(
            routes!(transfer_any),
            &[
                &RequestError::ReauthenticationRequired,
                &WorkspacesError::NotFound,
                &WorkspacesError::MemberNotFound,
                &WorkspacesError::AlreadyOwner,
            ],
        )
}

/// The query of `GET /v1/superadmin/workspaces` (WORKSPACES-029).
#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(deny_unknown_fields)]
pub(crate) struct EveryQuery {
    /// How many workspaces a page holds.
    #[param(value_type = Option<Limit>, inline)]
    limit: Option<String>,
    /// The `next_cursor` of the page before.
    #[param(value_type = Option<Cursor>, inline)]
    cursor: Option<String>,
    /// Only the workspaces whose name contains this, ignoring case (API-20).
    #[param(value_type = Option<Search>, inline)]
    search: Option<String>,
}

/// Lists every workspace of the deployment, the latest created first, each with its owner and
/// how many members it has, and nothing of its content.
#[utoipa::path(
    get,
    path = "/v1/superadmin/workspaces",
    tag = "workspaces",
    params(EveryQuery),
    responses(
        (status = 200, description = "A page of the deployment's workspaces.", body = List<WorkspaceOverview>),
    )
)]
async fn every(
    authorize: AuthorizeSuperadmin,
    query: Query<EveryQuery>,
) -> Result<axum::Json<List<WorkspaceOverview>>, Problem<WorkspacesError>> {
    let params = query.params();
    let mut errors = FieldErrors::new();
    let page = Page::read(
        query.route(),
        params.limit.as_deref(),
        params.cursor.as_deref(),
        &mut errors,
    );
    let search = Search::read(params.search.as_deref(), &mut errors);
    let (page, search) = errors
        .finish_query(page.zip(search))
        .map_err(WorkspacesError::from)?;
    let (mut uow, superadmin) = authorize.open().await.map_err(WorkspacesError::from)?;
    let list = service::every(&mut uow, &superadmin, search.as_ref(), &page).await?;
    Ok(axum::Json(list))
}

/// What a superadmin's creation of a workspace takes (WORKSPACES-031).
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct CreateOwnRequest {
    /// The workspace's name (WORKSPACES-002).
    #[schema(value_type = WorkspaceName)]
    name: String,
}

impl TryFrom<CreateOwnRequest> for WorkspaceName {
    type Error = RequestError;

    fn try_from(request: CreateOwnRequest) -> Result<Self, Self::Error> {
        let mut errors = FieldErrors::new();
        let name = errors.check("/name", Self::parse(&request.name));
        errors.finish(name)
    }
}

/// Creates a workspace, which the caller owns.
#[utoipa::path(
    post,
    path = "/v1/superadmin/workspaces",
    tag = "workspaces",
    request_body = CreateOwnRequest,
    params(
        ("Idempotency-Key" = inline(Option<IdempotencyKey>), Header,
            description = "A key of the caller's own, as a quoted string, so a retry creates nothing twice (API-12)."),
    ),
    responses(
        (status = 201, description = "The new workspace, which the caller owns.", body = Workspace,
            headers(
                ("location" = String, description = "The new workspace: `/v1/workspaces/{id}`."),
                ("etag" = String, description = "The workspace's version, which a rename's `If-Match` names (API-13)."),
            )),
    )
)]
async fn create_own(
    authorize: AuthorizeSuperadmin,
    request: Idempotent<CreateOwnRequest>,
) -> Result<ResourceResponse<Workspace>, Problem<WorkspacesError>> {
    let name = WorkspaceName::try_from(request.body).map_err(WorkspacesError::from)?;
    let (uow, superadmin) = authorize.open().await.map_err(WorkspacesError::from)?;
    let created = service::create(uow, &superadmin, request.key.as_ref(), name).await?;
    let location = format!("/v1/workspaces/{}", created.workspace.id);
    Ok(ResourceResponse::created(created.workspace, location).tagged(created.version))
}

/// Deletes a workspace of the deployment, with everything in it, whoever its members are.
#[utoipa::path(
    delete,
    path = "/v1/superadmin/workspaces/{workspace_id}",
    tag = "workspaces",
    params(
        ("workspace_id" = WorkspaceId, Path, description = "The workspace."),
    ),
    responses(
        (status = 204, description = "The workspace is deleted, with everything in it."),
    )
)]
async fn delete_any(
    authorize: AuthorizeSuperadmin,
    params: PathIds,
) -> Result<StatusCode, Problem<WorkspacesError>> {
    let workspace = params.id("workspace_id").map(WorkspaceId::from_uuid);
    let (uow, superadmin) = authorize.open().await.map_err(WorkspacesError::from)?;
    service::delete(uow, &superadmin, workspace).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// What a superadmin's transfer of a workspace takes (WORKSPACES-032).
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct TransferAnyRequest {
    /// The address of the account of the member who is to own the workspace, whatever their role
    /// (WORKSPACES-032).
    #[schema(value_type = EmailAddress)]
    email: String,
}

impl TryFrom<TransferAnyRequest> for EmailAddress {
    type Error = RequestError;

    fn try_from(request: TransferAnyRequest) -> Result<Self, Self::Error> {
        let mut errors = FieldErrors::new();
        let email = errors.check("/email", Self::parse(&request.email));
        errors.finish(email)
    }
}

/// Transfers a workspace of the deployment to a member other than its owner, whatever their role,
/// and makes its owner before an admin, whoever its members are.
#[utoipa::path(
    post,
    path = "/v1/superadmin/workspaces/{workspace_id}/transfer",
    tag = "workspaces",
    request_body = TransferAnyRequest,
    params(
        ("workspace_id" = WorkspaceId, Path, description = "The workspace."),
    ),
    responses(
        (status = 204, description = "The member owns the workspace, and its owner before is an admin."),
    )
)]
async fn transfer_any(
    State(mail): State<Mail>,
    authorize: AuthorizeSuperadmin,
    params: PathIds,
    request: Json<TransferAnyRequest>,
) -> Result<StatusCode, Problem<WorkspacesError>> {
    let to = EmailAddress::try_from(request.0).map_err(WorkspacesError::from)?;
    let workspace = params.id("workspace_id").map(WorkspaceId::from_uuid);
    let (uow, superadmin) = authorize.open().await.map_err(WorkspacesError::from)?;
    service::transfer(uow, &superadmin, &mail, workspace, &to).await?;
    Ok(StatusCode::NO_CONTENT)
}
