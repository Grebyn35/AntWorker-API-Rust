//! The events `accounts` publishes, each with its payload, which the event catalog documents
//! (API-19, REALTIME-008).
#![expect(
    clippy::disallowed_methods,
    reason = "a module declares its events here (the platform spec's events)"
)]

use platform::{
    events::{UserEvent, WorkspaceEvent},
    types::{UserId, WorkspaceId},
};
use serde::Serialize;
use utoipa::ToSchema;

use super::model::TermsVersion;
use crate::modules::access::MembersRead;

/// The user's record changed, sent to their own streams (ACCOUNTS-007, AUTH-075).
pub(super) const USER_UPDATED: UserEvent<UserUpdated> = UserEvent::new("user.updated");

/// A member's record changed, such as their name, sent in each workspace they belong to, to the
/// members who may list members (ACCOUNTS-007).
pub(super) const MEMBER_UPDATED: WorkspaceEvent<MembersRead, MemberUpdated> =
    WorkspaceEvent::new("member.updated");

/// The user requested an export of their data, sent to their own streams (ACCOUNTS-020).
pub(super) const EXPORT_REQUESTED: UserEvent<ExportChanged> = UserEvent::new("export.requested");

/// The user's export is ready to download, sent to their own streams (ACCOUNTS-023).
pub(super) const EXPORT_COMPLETED: UserEvent<ExportChanged> = UserEvent::new("export.completed");

/// The user's export failed: the last attempt of its job failed (ACCOUNTS-023), or it was still
/// pending 24 hours after its request (ACCOUNTS-027). Sent to their own streams.
pub(super) const EXPORT_FAILED: UserEvent<ExportChanged> = UserEvent::new("export.failed");

/// The user accepted a version of the deployment's terms of service, sent to their own streams,
/// so each of their clients that shows the terms learns of it at once (ACCOUNTS-037).
pub(super) const TERMS_ACCEPTED: UserEvent<TermsAccepted> = UserEvent::new("terms.accepted");

/// The payload of `terms.accepted`: the version that the user accepted, which the deployment's
/// capabilities name to anyone (API-19).
#[derive(Debug, Serialize, ToSchema)]
pub(super) struct TermsAccepted {
    /// The version, as the deployment named it.
    pub(super) version: TermsVersion,
}

/// The payload of `user.updated`: the user's record changed, which a client reads through
/// `GET /v1/users/me`, since a name is personal data (API-19).
#[derive(Debug, Serialize, ToSchema)]
pub(super) struct UserUpdated {
    /// The user.
    pub(super) user_id: UserId,
}

/// The payload of `export.requested`, `export.completed` and `export.failed`: the export, which a
/// client reads through `GET /v1/users/me/exports/{export_id}` (API-19).
#[derive(Debug, Serialize, ToSchema)]
pub(super) struct ExportChanged {
    /// The export.
    pub(super) export_id: uuid::Uuid,
}

/// The payload of `member.updated`: a member's record changed, which a client reads through the
/// workspace's members, since a name is personal data (API-19).
#[derive(Debug, Serialize, ToSchema)]
pub(super) struct MemberUpdated {
    /// The workspace.
    pub(super) workspace_id: WorkspaceId,
    /// The member.
    pub(super) user_id: UserId,
}
