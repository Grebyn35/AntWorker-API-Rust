//! The capabilities endpoint (SYSTEM-001).

use axum::{Json, extract::State};
use platform::http::Routes;
use serde::Serialize;
use utoipa::ToSchema;
use utoipa_axum::routes;

/// The features this deployment offers.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub(crate) struct Capabilities {
    /// One member per feature a deployment can turn off, `true` while the feature is on, and one
    /// per part of the template that changes what a client offers, `true` while the fork keeps it. A
    /// feature or a part this API doesn't have is absent.
    features: Features,
    /// The OAuth providers that a user signs in through, each of which the deployment
    /// configures, ordered by key, with what a client builds the authorization request from
    /// (AUTH-081).
    sign_in_providers: Vec<SignInProvider>,
    /// The deployment's terms of service, which a registration accepts by naming their version,
    /// or null while the deployment names none (ACCOUNTS-035, AUTH-107).
    // part: workspace_setup
    /// A reset that gives an account with no identity its first way in accepts them by naming
    /// their version too (AUTH-109).
    // end part: workspace_setup
    terms_of_service: Option<TermsOfService>,
}

/// The deployment's terms of service, as the capabilities give them (ACCOUNTS-035).
#[derive(Clone, Debug, Serialize, ToSchema)]
pub(crate) struct TermsOfService {
    /// The version in force, which a registration and an acceptance name.
    pub(crate) version: String,
    /// Where a user reads them.
    pub(crate) url: String,
}

/// An OAuth provider that a user signs in through, as the capabilities list it, with what a
/// client builds the authorization request from (AUTH-081).
#[derive(Clone, Debug, Serialize, ToSchema)]
pub(crate) struct SignInProvider {
    /// Its key, which a sign-in's `provider` names.
    pub(crate) provider: &'static str,
    /// Its name, as a client shows it.
    pub(crate) name: String,
    /// The URL of its authorization endpoint.
    pub(crate) authorization_endpoint: String,
    /// The scopes that the authorization request asks for.
    pub(crate) scopes: Vec<String>,
    /// The deployment's clients, each with the redirect URIs it lists.
    pub(crate) clients: Vec<SignInClient>,
}

/// A client of a provider, as the capabilities list it (AUTH-081).
#[derive(Clone, Debug, Serialize, ToSchema)]
pub(crate) struct SignInClient {
    /// The client's ID, which the provider issued, and the authorization request names.
    pub(crate) client_id: String,
    /// The redirect URIs it lists, of which the authorization request names one.
    pub(crate) redirect_uris: Vec<String>,
}

impl Capabilities {
    /// The capabilities of a deployment with `features`, whose users sign in through
    /// `sign_in_providers`, and accept `terms_of_service`, if it names them.
    pub(crate) fn new(
        features: Features,
        sign_in_providers: Vec<SignInProvider>,
        terms_of_service: Option<TermsOfService>,
    ) -> Self {
        Self {
            features,
            sign_in_providers,
            terms_of_service,
        }
    }
}

/// Each feature a deployment can turn off, and whether it is on, and each part of the template that
/// the fork keeps and that changes what a client offers (ADR-0118). A member of a part, or of a
/// part's feature, is absent from a fork that leaves the part out, so no schema requires it.
#[derive(Clone, Copy, Debug, Serialize, ToSchema)]
pub(crate) struct Features {
    /// Whether the deployment sends email (PLATFORM-022). While it is off, a client hides what
    /// needs email, such as a way to reset a password.
    email: bool,
    // part: workspace_creation
    /// The fork keeps users creating workspaces, so a client offers a user to create one.
    #[schema(required = false)]
    workspace_creation: bool,
    // end part: workspace_creation
    // part: invitations
    /// The fork keeps `invitations`, so a workspace's members invite others.
    #[schema(required = false)]
    invitations: bool,
    // end part: invitations
    // part: files
    /// The fork keeps `files`, so users upload files, avatars and workspace pictures.
    #[schema(required = false)]
    files: bool,
    // end part: files
    // part: superadmins
    /// The fork keeps `superadmins`, so a client offers a superadmin the deployment's workspaces.
    #[schema(required = false)]
    superadmins: bool,
    // end part: superadmins
    // part: client_telemetry
    /// Whether the deployment forwards its clients' telemetry (CLIENT_TELEMETRY-010). While it
    /// is on, a client asks its user whether it may send their telemetry.
    #[schema(required = false)]
    client_telemetry: bool,
    // end part: client_telemetry
}

impl Features {
    /// The features of a deployment that sends email while `email` is on, with every part of
    /// the template that the fork keeps.
    pub(crate) fn new(email: bool) -> Self {
        Self {
            email,
            // part: workspace_creation
            workspace_creation: true,
            // end part: workspace_creation
            // part: invitations
            invitations: true,
            // end part: invitations
            // part: files
            files: true,
            // end part: files
            // part: superadmins
            superadmins: true,
            // end part: superadmins
            // part: client_telemetry
            client_telemetry: false,
            // end part: client_telemetry
        }
    }

    // part: client_telemetry
    /// These features, of a deployment that forwards its clients' telemetry while `forwards` is
    /// on (CLIENT_TELEMETRY-010).
    #[must_use]
    pub(crate) fn client_telemetry(mut self, forwards: bool) -> Self {
        self.client_telemetry = forwards;
        self
    }
    // end part: client_telemetry
}

/// The module's routes, which take the deployment's capabilities.
pub(crate) fn routes() -> Routes<Capabilities> {
    Routes::new().public(routes!(capabilities), &[])
}

/// Lists the features a deployment can turn off, and whether each one is on.
#[utoipa::path(
    get,
    path = "/v1/capabilities",
    tag = "system",
    responses(
        (status = 200, description = "The deployment's features.", body = Capabilities),
    )
)]
async fn capabilities(State(capabilities): State<Capabilities>) -> Json<Capabilities> {
    Json(capabilities)
}
