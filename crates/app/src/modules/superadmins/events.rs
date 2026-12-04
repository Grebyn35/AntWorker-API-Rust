//! The events `superadmins` publishes, each with its payload, which the event catalog documents
//! (API-19, REALTIME-008).
#![expect(
    clippy::disallowed_methods,
    reason = "a module declares its events here (the platform spec's events)"
)]

use platform::{events::UserEvent, types::UserId};
use serde::Serialize;
use utoipa::ToSchema;

/// An operator made the user a superadmin, sent to their own streams (SUPERADMINS-001).
pub(super) const SUPERADMIN_ADDED: UserEvent<SuperadminChanged> =
    UserEvent::new("superadmin.added");

/// An operator ended the user's being a superadmin, sent to their own streams
/// (SUPERADMINS-003).
pub(super) const SUPERADMIN_REMOVED: UserEvent<SuperadminChanged> =
    UserEvent::new("superadmin.removed");

/// The payload of `superadmin.added` and `superadmin.removed`: the user, whose clients read
/// whether they are a superadmin from the event's name, or through
/// `GET /v1/users/me/superadmin` (API-19).
#[derive(Debug, Serialize, ToSchema)]
pub(super) struct SuperadminChanged {
    /// The user.
    pub(super) user_id: UserId,
}
