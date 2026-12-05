//! Inviting, listing the caller's invitations, and accepting or declining one (the invitations
//! spec's Routes). What a workspace's members do with its invitations is in `managing.rs`.

mod managing;

use axum::{extract::State, http::StatusCode};
use platform::{
    authn::Principal,
    authz::Authorize,
    errors::{Problem, RequestError},
    http::{FieldErrors, Idempotent, IfMatch, PathIds, Query, ResourceResponse, Routes},
    idempotency::IdempotencyKey,
    lists::{Cursor, Limit, List, Page, Search},
    rate_limit::RateLimits,
    types::{Client, EmailAddress, WorkspaceId},
};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::routes;

use super::{
    error::InvitationsError,
    events::{
        INVITATION_CANCELLED, INVITATION_CREATED, INVITATION_DECLINED, INVITATION_RECEIVED,
        INVITATION_REVISED, INVITATION_UPDATED, INVITATION_WITHDRAWN, MEMBER_JOINED,
        RECEIVED_INVITATION_DECLINED,
    },
    model::{Accepted, CurrentInvitation, Invitation, NewInvitation, ReceivedInvitation},
    service::{self, Invitations},
};
use crate::modules::access::{InvitationsCreate, Role};

/// The module's routes, which take its state, and the events they publish.
pub(crate) fn routes() -> Routes<Invitations> {
    Routes::new()
        .events(&[
            &INVITATION_RECEIVED,
            &INVITATION_REVISED,
            &INVITATION_WITHDRAWN,
            &RECEIVED_INVITATION_DECLINED,
            &INVITATION_CREATED,
            &INVITATION_UPDATED,
            &INVITATION_CANCELLED,
            &INVITATION_DECLINED,
            &MEMBER_JOINED,
        ])
        .workspace::<InvitationsCreate>(routes!(invite), &[&InvitationsError::AlreadyMember])
        .user(routes!(received), &[])
        .user(
            routes!(accept),
            &[
                &InvitationsError::NotFound,
                &InvitationsError::Expired,
                &InvitationsError::AlreadyMember,
            ],
        )
        .user(routes!(decline), &[&InvitationsError::NotFound])
        .merge(managing::routes())
}

/// What inviting takes (INVITATIONS-001).
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct InviteRequest {
    /// The invitee's address (ACCOUNTS-002).
    #[schema(value_type = EmailAddress)]
    email: String,
    /// The role to offer, which must rank below the inviter's (ACCESS-004).
    #[schema(value_type = Role)]
    role: String,
}

impl TryFrom<InviteRequest> for NewInvitation {
    type Error = RequestError;

    fn try_from(request: InviteRequest) -> Result<Self, Self::Error> {
        let mut errors = FieldErrors::new();
        let email = errors.check("/email", EmailAddress::parse(&request.email));
        let role = errors.check("/role", Role::parse(&request.role));
        errors.finish(email.zip(role).map(|(email, role)| Self { email, role }))
    }
}

/// Invites an email address to the workspace, at a role below the caller's.
#[utoipa::path(
    post,
    path = "/v1/workspaces/{workspace_id}/invitations",
    tag = "invitations",
    request_body = InviteRequest,
    params(
        ("workspace_id" = WorkspaceId, Path, description = "The workspace."),
        ("Idempotency-Key" = inline(Option<IdempotencyKey>), Header,
            description = "A key of the caller's own, as a quoted string, so a retry invites once (API-12)."),
        ("If-Match" = Option<String>, Header,
            description = "The `ETag` of the version of the address's invitation that the client refreshes, so that the refresh fails rather than overwrite a change made since the client read it, and creates no invitation where the address holds none (API-13)."),
    ),
    responses(
        (status = 201, description = "The new invitation.", body = Invitation,
            headers(
                ("location" = String, description = "The new invitation: `/v1/workspaces/{workspace_id}/invitations/{id}`."),
                ("etag" = String, description = "The invitation's version, which the `If-Match` of a change of its role, or of a refresh, names (API-13)."),
            )),
        (status = 200, description = "The address's invitation to the workspace, expired or not, refreshed in place.", body = Invitation,
            headers(("etag" = String, description = "The invitation's new version (API-13)."))),
    )
)]
async fn invite(
    State(invitations): State<Invitations>,
    limits: RateLimits,
    authorize: Authorize<InvitationsCreate>,
    if_match: IfMatch,
    request: Idempotent<InviteRequest>,
) -> Result<ResourceResponse<Invitation>, Problem<InvitationsError>> {
    let input = NewInvitation::try_from(request.body).map_err(InvitationsError::from)?;
    let invited = service::invite(
        &limits,
        authorize,
        request.key.as_ref(),
        if_match.versions(),
        input,
        &invitations,
    )
    .await?;
    let CurrentInvitation {
        invitation,
        version,
    } = invited.current;
    if !invited.created {
        return Ok(ResourceResponse::ok(invitation).tagged(version));
    }
    let location = format!(
        "/v1/workspaces/{}/invitations/{}",
        invitation.workspace_id, invitation.id
    );
    Ok(ResourceResponse::created(invitation, location).tagged(version))
}

/// The query of `GET /v1/users/me/invitations` (INVITATIONS-004).
#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReceivedQuery {
    /// How many invitations a page holds.
    #[param(value_type = Option<Limit>, inline)]
    limit: Option<String>,
    /// The `next_cursor` of the page before.
    #[param(value_type = Option<Cursor>, inline)]
    cursor: Option<String>,
    /// Only the invitations to workspaces whose name contains this, ignoring case (API-20).
    #[param(value_type = Option<Search>, inline)]
    search: Option<String>,
}

/// Lists the caller's unexpired invitations in every workspace, the latest first.
#[utoipa::path(
    get,
    path = "/v1/users/me/invitations",
    tag = "invitations",
    params(ReceivedQuery),
    responses(
        (status = 200, description = "A page of the caller's invitations.", body = List<ReceivedInvitation>),
    )
)]
async fn received(
    State(invitations): State<Invitations>,
    client: Client,
    principal: Principal,
    query: Query<ReceivedQuery>,
) -> Result<axum::Json<List<ReceivedInvitation>>, Problem<InvitationsError>> {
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
        .map_err(InvitationsError::from)?;
    let list = service::received(
        &invitations.database,
        &client,
        &principal,
        search.as_ref(),
        &page,
    )
    .await?;
    Ok(axum::Json(list))
}

/// Accepts an invitation addressed to the caller, who joins its workspace at its role.
#[utoipa::path(
    post,
    path = "/v1/users/me/invitations/{invitation_id}/accept",
    tag = "invitations",
    params(
        ("invitation_id" = uuid::Uuid, Path, description = "The invitation."),
    ),
    responses(
        (status = 200, description = "The workspace the caller joined, at their role.", body = Accepted),
    )
)]
async fn accept(
    State(invitations): State<Invitations>,
    client: Client,
    principal: Principal,
    params: PathIds,
) -> Result<axum::Json<Accepted>, Problem<InvitationsError>> {
    let id = params.id("invitation_id");
    let accepted = service::accept(&invitations.database, &client, &principal, id).await?;
    Ok(axum::Json(accepted))
}

/// Declines an invitation addressed to the caller, expired or not.
#[utoipa::path(
    post,
    path = "/v1/users/me/invitations/{invitation_id}/decline",
    tag = "invitations",
    params(
        ("invitation_id" = uuid::Uuid, Path, description = "The invitation."),
    ),
    responses(
        (status = 204, description = "The invitation was declined."),
    )
)]
async fn decline(
    State(invitations): State<Invitations>,
    client: Client,
    principal: Principal,
    params: PathIds,
) -> Result<StatusCode, Problem<InvitationsError>> {
    let id = params.id("invitation_id");
    service::decline(&invitations.database, &client, &principal, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
