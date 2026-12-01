//! Authentication: the `Principal` of a request, which the `SessionVerifier` that `auth`
//! implements proves from the request's access token, read from the `Authorization` header or a
//! browser's cookie (ADR-0018, ADR-0061), the audit scope a proof gives an entry, and the
//! `Erasure` of an account that its user, or the operator, deletes (ADR-0031). A caller whose account
//! must still prove its email address is refused, but on the routes that proving it needs
//! (AUTH-025, ADR-0067), and so is one without a second factor while the deployment requires one, but
//! on the routes that proving the address or setting one up needs (AUTH-070, ADR-0133).
// part: files
//! On a download route, the session that a signed URL names proves it instead (PLATFORM-080,
//! ADR-0113).
// end part: files

use std::{
    collections::HashSet,
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
};

use axum::{
    extract::FromRequestParts,
    http::{header, request::Parts},
    response::{IntoResponse, Response},
};

use crate::{
    db::UnitOfWork,
    errors::{Held, Internal, PlatformError, Problem, RequestError},
    http::Cookies,
    jobs::JobScope,
    rate_limit::{Bucket, Checked, LimitError, RateLimits},
    telemetry::names,
    types::{Client, SessionId, UserId, WorkspaceId},
};
// part: files
use crate::{
    http::signed::{self, Presented, TakesSignedUrl},
    signed_urls::SignedUrls,
};
// end part: files

/// The name of the cookie that holds a browser's access token, after `__Host-` (AUTH-015).
pub const ACCESS_COOKIE: &str = "access_token";

/// The authenticated caller of a request: a user, through one of their sessions. Outside tests,
/// only `auth` builds one, after a successful credential check or a registration; clippy bans
/// [`Principal::new`] elsewhere.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Principal {
    user_id: UserId,
    session_id: SessionId,
}

impl Principal {
    /// The principal of `user_id`, signed in through `session_id`.
    pub fn new(user_id: UserId, session_id: SessionId) -> Self {
        Self {
            user_id,
            session_id,
        }
    }

    /// The caller.
    pub fn user_id(&self) -> UserId {
        self.user_id
    }

    /// The session the caller signed in through.
    pub fn session_id(&self) -> SessionId {
        self.session_id
    }

    /// The scope of an audit entry this caller records: their own log, with them as the actor.
    pub fn audit_scope(&self) -> AuditScope {
        AuditScope {
            log: Log::User(self.user_id),
            actor: Some(self.user_id),
        }
    }

    /// The scope of a job this caller's operation enqueues: their own (PLATFORM-013).
    pub fn job_scope(&self) -> JobScope {
        JobScope::proven(Some(self.user_id), None)
    }

    // part: workspace_creation
    /// The scope of the entry that records this caller creating `workspace`, whose ID the
    /// database just gave it: the workspace's log, with them as the actor, before any
    /// `Authorized<P>` can name it (WORKSPACES-001). Only a user's creation of a workspace calls
    /// it; clippy bans it elsewhere.
    pub fn founder_scope(&self, workspace: WorkspaceId) -> AuditScope {
        AuditScope {
            log: Log::Workspace(workspace),
            actor: Some(self.user_id),
        }
    }
    // end part: workspace_creation

    // part: invitations
    /// The scope of the entry that records this caller accepting or declining an invitation of
    /// `workspace` addressed to them: the workspace's log, with them as the actor, though no
    /// `Authorized<P>` can name it, since they aren't its member yet, or won't be
    /// (INVITATIONS-005, INVITATIONS-017). Only accepting and declining an invitation call it;
    /// clippy bans it elsewhere.
    pub fn invitee_scope(&self, workspace: WorkspaceId) -> AuditScope {
        AuditScope {
            log: Log::Workspace(workspace),
            actor: Some(self.user_id),
        }
    }
    // end part: invitations
}

/// The account that a deletion erases, whose user each module's personal data contract erases
/// what it keeps of (ADR-0031): one that its user deletes, whom their [`Principal`] proves, or one
/// that the operator deletes through the subcommand `delete-account`, which no proof names
/// (ACCOUNTS-039, ADR-0271).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Erasure {
    user_id: UserId,
    by: Deleter,
}

/// Who deletes an account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Deleter {
    /// Its user, whom their session proved.
    User,
    /// The operator, through the subcommand `delete-account`.
    Operator,
}

impl Erasure {
    /// The deletion of the account of `principal`, the user who deletes it, once a per-action
    /// limit has counted it, as the email that tells their address needs (SEC-13).
    pub fn own(principal: &Principal, _checked: &Checked) -> Self {
        Self {
            user_id: principal.user_id,
            by: Deleter::User,
        }
    }

    /// The operator's deletion of the account of `user_id`, which no proof names (ACCOUNTS-039).
    /// Only the operator's deletion in `accounts` calls it; clippy bans it elsewhere.
    pub fn operator(user_id: UserId) -> Self {
        Self {
            user_id,
            by: Deleter::Operator,
        }
    }

    /// The user whose account the deletion erases.
    pub fn user_id(&self) -> UserId {
        self.user_id
    }

    /// Whether the operator deletes the account, rather than its user (ACCOUNTS-015).
    pub fn by_operator(&self) -> bool {
        self.by == Deleter::Operator
    }

    /// The proof that the deletion's email, which tells the user's address, sends with: for the
    /// user's own deletion, that a per-action limit counted it, which `Erasure::own` took, and for
    /// the operator's, which a subcommand runs and no per-action limit counts, the operator's
    /// (SEC-13, ACCOUNTS-015).
    pub fn checked(&self) -> Checked {
        Checked::new()
    }

    /// The scope of a job that the deletion enqueues once it has erased the user's data, such as
    /// the email that tells their address: no one's, since the user is gone, so no job names them
    /// (DATA-23, ACCOUNTS-015). Only the personal data contract of `accounts` calls it; clippy
    /// bans it elsewhere.
    pub fn erased_job_scope(&self) -> JobScope {
        JobScope::none()
    }

    /// The scope of the entry that records the user leaving `workspace` as their account is
    /// deleted: the workspace's log, with them as the actor where their own deletion's
    /// [`Principal`] proves them, whom deleting their row then sets to null, and with none where
    /// the operator deletes it, since only a proof gives an entry an actor (ACCOUNTS-014,
    /// AUDIT-002, AUDIT-006). Only the personal data contract of `workspaces` calls it; clippy
    /// bans it elsewhere.
    pub fn leaver_scope(&self, workspace: WorkspaceId) -> AuditScope {
        AuditScope {
            log: Log::Workspace(workspace),
            actor: match self.by {
                Deleter::User => Some(self.user_id),
                Deleter::Operator => None,
            },
        }
    }
}

/// The log an audit entry belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Log {
    /// A user's own log.
    User(UserId),
    /// A workspace's log.
    Workspace(WorkspaceId),
}

/// The log and the actor of an audit entry. Only a proof builds one with an actor, so no module
/// records an entry as someone the request didn't prove it is (AUDIT-002).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuditScope {
    log: Log,
    actor: Option<UserId>,
}

impl AuditScope {
    /// The log of the account that an unauthenticated request acted on, such as with a failed
    /// sign-in, or that an operator's subcommand acted on, with no actor.
    pub fn attempt(user_id: UserId) -> Self {
        Self {
            log: Log::User(user_id),
            actor: None,
        }
    }

    // part: workspace_setup
    /// The log of `workspace`, which the operator's setup of it just created, with no actor,
    /// since an operator's subcommand acts for no user (WORKSPACES-023). Only that setup calls
    /// it; clippy bans it elsewhere.
    pub fn setup(workspace: WorkspaceId) -> Self {
        Self {
            log: Log::Workspace(workspace),
            actor: None,
        }
    }
    // end part: workspace_setup

    /// The log `log`, with no actor, for an entry that a job's run records for the user the job
    /// runs for, which only `JobContext` builds (DATA-22).
    pub(crate) fn unattributed(log: Log) -> Self {
        Self { log, actor: None }
    }

    /// The log `log`, with `actor` as the actor, which only `platform::authz` builds: its
    /// proofs of a caller, and its `Refusal`, the record of a refused request.
    pub(crate) fn proven(log: Log, actor: UserId) -> Self {
        Self {
            log,
            actor: Some(actor),
        }
    }

    /// The log the entry belongs to.
    pub fn log(&self) -> Log {
        self.log
    }

    /// The user who acted, when a proof names one.
    pub fn actor(&self) -> Option<UserId> {
        self.actor
    }
}

/// What a credential proves: its principal, whether the principal's account must still prove
/// its email address before the API serves it anything but proving it (AUTH-025, ADR-0067), and
/// whether it must set up a second factor before the API serves it anything but that (AUTH-070,
/// ADR-0133).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verified {
    /// The caller.
    pub principal: Principal,
    /// Whether the deployment sends email and the caller's account hasn't proved its address.
    pub email_verification_required: bool,
    /// Whether the deployment requires a second factor and the caller's account has none.
    pub second_factor_setup_required: bool,
}

/// Where a request keeps the caller whom its session proved, for the pipeline's check of a
/// request that failed on a foreign key: whether the caller's session still lasts
/// (PLATFORM-097). A lock that a panic poisoned still holds a whole caller, or none, since each
/// change of it is one assignment, so it is taken as it is.
#[derive(Clone, Default)]
pub(crate) struct Proved(Arc<Mutex<Option<Principal>>>);

impl Proved {
    /// Keeps `principal` as the request's caller.
    fn keep(&self, principal: &Principal) {
        *self.0.lock().held() = Some(principal.clone());
    }

    /// The request's caller, if a session proved one.
    pub(crate) fn caller(&self) -> Option<Principal> {
        self.0.lock().held().clone()
    }
}

/// The marker of a route that proving the caller's email address needs, such as signing out,
/// which a caller whose account must still prove it may call (AUTH-025).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Verifying;

/// The marker of a route that setting up a second factor needs, such as confirming a setup,
/// which a caller whose account has none may call while the deployment requires one (AUTH-070).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Enrolling;

/// Why a credential proves no principal.
#[derive(Debug)]
pub enum Unverified {
    /// No session has the credential, or its session doesn't last.
    Unknown,
    /// The credential's time has passed, as an expired access token's has.
    Expired,
    /// The check failed.
    Failed(Internal),
}

/// A boxed future, so `platform` can hold a verifier without knowing its type.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Verifies an access token and proves the principal it belongs to, which `auth` implements for
/// `platform` (ARCH-13).
pub trait SessionVerifier: Send + Sync {
    /// The principal whose session holds `token` as its access token, for a request from
    /// `client`, and whether its account must still prove its email address or set up a second
    /// factor.
    fn verify<'a>(
        &'a self,
        token: &'a str,
        client: &'a Client,
    ) -> BoxFuture<'a, Result<Verified, Unverified>>;

    // part: files
    /// The principal of the session `session`, while it lasts, for a signed URL that acts for it
    /// until `until`, for a request from `client`: [`Unverified::Expired`] once `until` has
    /// passed, by the database's clock (DATA-03), and [`Unverified::Unknown`] for a session
    /// that doesn't last (AUTH-020), and whether its account must still prove its email address
    /// or set up a second factor.
    fn session<'a>(
        &'a self,
        session: SessionId,
        until: time::OffsetDateTime,
        client: &'a Client,
    ) -> BoxFuture<'a, Result<Verified, Unverified>>;
    // end part: files

    /// The sessions of `principals` that still last, read inside `uow`: those that can still be
    /// refreshed, for the hub's re-check of its streams (SEC-06).
    fn lasting<'a>(
        &'a self,
        uow: &'a mut UnitOfWork,
        principals: &'a [Principal],
    ) -> BoxFuture<'a, Result<HashSet<SessionId>, Internal>>;
}

/// What authenticating a request takes: the verifier, and the user's rate-limit bucket.
#[derive(Clone)]
pub struct Authenticator {
    /// The verifier of access tokens.
    pub verifier: Arc<dyn SessionVerifier>,
    // part: files
    /// The checker of downloads' signed URLs (PLATFORM-080).
    pub signed: SignedUrls,
    // end part: files
    /// The bucket of each user's requests (PLATFORM-054).
    pub user_bucket: Bucket,
}

impl<S: Send + Sync> FromRequestParts<S> for Principal {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let Some(authenticator) = parts.extensions.get::<Authenticator>().cloned() else {
            return Err(
                Problem(Internal::new("the request carries no authenticator")).into_response(),
            );
        };
        let client = Client::from_request_parts(parts, state).await?;
        let verified = authenticator
            .verified(parts, &client)
            .await
            .map_err(|error| Problem(error).into_response())?;
        let principal = verified.principal;
        if let Some(proved) = parts.extensions.get::<Proved>() {
            proved.keep(&principal);
        }
        // The request's span carries the caller the session proved (OBS-09).
        tracing::Span::current().record(names::USER_ID, principal.user_id.to_string());
        let limits = RateLimits::from_request_parts(parts, state).await?;
        let user = principal.user_id.uuid();
        limits
            .check_user(authenticator.user_bucket, user.as_bytes())
            .await
            .map_err(|error| match error {
                LimitError::RateLimited => rejection(RequestError::RateLimited),
                LimitError::Internal(error) => Problem(error).into_response(),
            })?;
        // Once the user's bucket counted the request, a caller whose account must still prove
        // its address is refused, but on a route that proving it needs (AUTH-025, PLATFORM-054),
        // and then one whose account must set up a second factor, but on a route that proving the
        // address or setting the factor up needs (AUTH-070).
        let verifying = parts.extensions.get::<Verifying>().is_some();
        if verified.email_verification_required && !verifying {
            return Err(rejection(RequestError::EmailUnverified));
        }
        let enrolling = parts.extensions.get::<Enrolling>().is_some();
        if verified.second_factor_setup_required && !verifying && !enrolling {
            return Err(rejection(RequestError::SecondFactorSetupRequired));
        }
        Ok(principal)
    }
}

impl Authenticator {
    /// What the request's credential proves, for a request from `client`.
    async fn verified(&self, parts: &Parts, client: &Client) -> Result<Verified, PlatformError> {
        // part: files
        if let Some(verified) = self.signed_session(parts, client).await? {
            return Ok(verified);
        }
        // end part: files
        let token = token(parts)?;
        self.verifier
            .verify(&token, client)
            .await
            .map_err(|unverified| refusal(unverified, RequestError::AccessTokenExpired))
    }

    // part: files
    /// What the session that the request's signed URL names proves, on a download route that
    /// takes one, or none when the request holds none of the URL's parameters, so that its
    /// credential proves it (PLATFORM-080).
    async fn signed_session(
        &self,
        parts: &Parts,
        client: &Client,
    ) -> Result<Option<Verified>, PlatformError> {
        if parts.extensions.get::<TakesSignedUrl>().is_none() {
            return Ok(None);
        }
        let signature = match signed::presented(parts) {
            Presented::None => return Ok(None),
            Presented::Malformed => return Err(RequestError::Unauthenticated.into()),
            Presented::Signed(signature) => signature,
        };
        let until = signature
            .expires_at()
            .filter(|_| self.signed.matches(parts.uri.path(), &signature))
            .ok_or(RequestError::Unauthenticated)?;
        self.verifier
            .session(signature.session(), until, client)
            .await
            .map(Some)
            .map_err(|unverified| refusal(unverified, RequestError::SignedUrlExpired))
    }
    // end part: files
}

/// The request's access token: from the `Authorization` header, which must then be `Bearer` and
/// a token, or, without one, from the access cookie (AUTH-009).
fn token(parts: &Parts) -> Result<String, RequestError> {
    if let Some(value) = parts.headers.get(header::AUTHORIZATION) {
        return value
            .to_str()
            .ok()
            .and_then(|value| value.split_once(' '))
            .filter(|(scheme, token)| scheme.eq_ignore_ascii_case("bearer") && !token.is_empty())
            .map(|(_, token)| token.trim().to_owned())
            .ok_or(RequestError::Unauthenticated);
    }
    match Cookies::of(parts).credential(ACCESS_COOKIE)? {
        Some(token) if !token.is_empty() => Ok(token.to_owned()),
        _ => Err(RequestError::Unauthenticated),
    }
}

fn rejection(error: RequestError) -> Response {
    Problem(error).into_response()
}

/// The refusal of a credential that proves no principal, `expired` being the one for a
/// credential past its time.
fn refusal(unverified: Unverified, expired: RequestError) -> PlatformError {
    match unverified {
        Unverified::Unknown => RequestError::Unauthenticated.into(),
        Unverified::Expired => expired.into(),
        Unverified::Failed(error) => error.into(),
    }
}
