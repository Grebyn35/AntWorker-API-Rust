//! The events `auth` publishes, each with its payload, which the event catalog documents
//! (API-19, REALTIME-008).
#![expect(
    clippy::disallowed_methods,
    reason = "a module declares its events here (the platform spec's events)"
)]

use platform::{
    events::UserEvent,
    types::{SessionId, UserId},
};
use serde::Serialize;
use utoipa::ToSchema;

/// One of the user's sessions started, sent to their own streams (AUTH-046).
pub(super) const SESSION_CREATED: UserEvent<SessionChanged> = UserEvent::new("session.created");

/// One of the user's sessions ended, sent to their own streams (AUTH-046).
pub(super) const SESSION_ENDED: UserEvent<SessionChanged> = UserEvent::new("session.ended");

/// A way of signing in joined the user's identities, a password or an account at a provider,
/// sent to their own streams (AUTH-089).
pub(super) const IDENTITY_ADDED: UserEvent<IdentityChanged> = UserEvent::new("identity.added");

/// One of the user's identities was removed, sent to their own streams (AUTH-089).
pub(super) const IDENTITY_REMOVED: UserEvent<IdentityChanged> = UserEvent::new("identity.removed");

/// An authenticator app became the user's, by a setup that they confirmed, sent to their own
/// streams (AUTH-110).
pub(super) const SECOND_FACTOR_ENABLED: UserEvent<SecondFactorsChanged> =
    UserEvent::new("second_factor.enabled");

/// The user removed their authenticator app, sent to their own streams (AUTH-110).
pub(super) const SECOND_FACTOR_REMOVED: UserEvent<SecondFactorsChanged> =
    UserEvent::new("second_factor.removed");

/// New recovery codes replaced the user's, as they asked, sent to their own streams (AUTH-110).
pub(super) const RECOVERY_CODES_ISSUED: UserEvent<SecondFactorsChanged> =
    UserEvent::new("recovery_codes.issued");

/// The payload of `identity.added` and `identity.removed`: the identity, which a client finds in
/// `GET /v1/users/me/identities` while the account holds it (API-19).
#[derive(Debug, Serialize, ToSchema)]
pub(super) struct IdentityChanged {
    /// The identity.
    pub(super) identity_id: uuid::Uuid,
}

/// The payload of `second_factor.enabled`, `second_factor.removed` and `recovery_codes.issued`:
/// the user, whose clients read their second factors again through
/// `GET /v1/users/me/second-factors`, since an app has no ID that a route answers (API-19).
#[derive(Debug, Serialize, ToSchema)]
pub(super) struct SecondFactorsChanged {
    /// The user.
    pub(super) user_id: UserId,
}

/// The payload of `session.created` and `session.ended`: the session, which a client finds in
/// `GET /v1/users/me/sessions` while it lasts, since a device's name is personal data (API-19).
#[derive(Debug, Serialize, ToSchema)]
pub(super) struct SessionChanged {
    /// The session.
    pub(super) session_id: SessionId,
}
