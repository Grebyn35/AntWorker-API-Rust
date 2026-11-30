//! The deployment's terms of service, as the tests name them (the accounts spec's "Terms of
//! service", ADR-0267).

use serde_json::{Value, json};

use super::{Api, Options, api::Response, users, users::SignedIn, with_fields};

/// The version of the terms in force that the tests' deployment names.
pub const VERSION: &str = "2027-01-15";

/// The version that the tests' deployment names once a deploy has changed its terms.
pub const CHANGED: &str = "2027-06-01";

/// Where the tests' deployment says its terms are read.
pub const URL: &str = "https://example.com/terms";

/// The options of a deployment that names the terms of [`VERSION`], read at [`URL`].
pub fn named() -> Options {
    naming_version(Options::default(), VERSION)
}

/// `options`, of a deployment that names the terms of `version`, read at [`URL`].
pub fn naming_version(options: Options, version: &str) -> Options {
    options.set("TERMS_VERSION", version).set("TERMS_URL", URL)
}

/// The API of a deployment that names its terms.
pub async fn naming() -> Api {
    Api::with(named()).await
}

/// Another instance of `api`'s deployment, on its database, that names the terms of [`CHANGED`],
/// as once a deploy changed the version: an account that registered with `api` hasn't accepted
/// them.
pub async fn changed(api: &Api) -> Api {
    api.instance(naming_version(Options::default(), CHANGED))
        .await
}

/// The body of a registration of `email`, as [`users::registration`] builds it, which names
/// [`VERSION`] as the terms that its user was shown (AUTH-107).
pub fn registration(email: &str) -> Value {
    with_fields(
        users::registration(email),
        json!({ "terms_version": VERSION }),
    )
}

/// Registers `email` with `api`, which names the terms of [`VERSION`], and returns the user and
/// their session, whose account has proved its address, as [`users::register`] does, and has
/// accepted that version (AUTH-107).
pub async fn register(api: &Api, email: &str) -> SignedIn {
    let user = users::registered(api, &registration(email)).await;
    users::verified(api, &user.user_id).await;
    user
}

/// Asserts that `response` is the refusal of a request that doesn't name the terms in force, as
/// a registration names them (AUTH-107).
pub fn refused(response: &Response, what: &str) {
    assert_eq!(response.status, 409, "{what}: {}", response.json());
    assert_eq!(
        response.json()["code"],
        "auth.terms_version_not_current",
        "{what}"
    );
    assert_eq!(
        response.json()["detail"],
        "The request names, as `terms_version`, the version of the terms of service that the \
         capabilities give, or none while they give none: read them again.",
        "{what}"
    );
}

/// `user` reads the terms and their acceptance of them (ACCOUNTS-036).
pub async fn read(api: &Api, user: &SignedIn) -> Response {
    api.get("/v1/users/me/terms")
        .bearer(&user.access)
        .send()
        .await
}

/// `user` accepts `version` of the terms (ACCOUNTS-037).
pub async fn accept(api: &Api, user: &SignedIn, version: &str) -> Response {
    api.post("/v1/users/me/terms/accept", &json!({ "version": version }))
        .bearer(&user.access)
        .send()
        .await
}

/// Each acceptance that `terms_acceptances` holds, as `<user> <version>`, the oldest first.
pub async fn acceptances(api: &Api) -> Vec<String> {
    api.database()
        .owner_reads(
            "SELECT user_id::text || ' ' || terms_version FROM terms_acceptances \
             ORDER BY created_at, id",
        )
        .await
}

/// Each event `terms.accepted`, as `<scope> <user> <payload>`, in the order of their positions.
pub async fn events(api: &Api) -> Vec<String> {
    api.database()
        .owner_reads(
            "SELECT scope || ' ' || user_id::text || ' ' || payload::text FROM events \
             WHERE name = 'terms.accepted' ORDER BY position",
        )
        .await
}

/// Records, as the owner of the schema, that the user `user_id` accepted `version` `days` days
/// ago.
pub async fn accepted(api: &Api, user_id: &str, version: &str, days: u32) {
    api.database()
        .owner_executes(&format!(
            "INSERT INTO terms_acceptances (user_id, terms_version, created_at) \
             VALUES ('{user_id}', '{version}', now() - interval '{days} days')"
        ))
        .await;
}
