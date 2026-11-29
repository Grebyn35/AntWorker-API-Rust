//! The deployment's terms of service, as the tests name them (the accounts spec's "Terms of
//! service", ADR-0267).

use serde_json::json;

use super::{Api, Options, api::Response, users::SignedIn};

/// The version of the terms in force that the tests' deployment names.
pub const VERSION: &str = "2027-01-15";

/// Where the tests' deployment says its terms are read.
pub const URL: &str = "https://example.com/terms";

/// The options of a deployment that names the terms of [`VERSION`], read at [`URL`].
pub fn named() -> Options {
    Options::default()
        .set("TERMS_VERSION", VERSION)
        .set("TERMS_URL", URL)
}

/// The API of a deployment that names its terms.
pub async fn naming() -> Api {
    Api::with(named()).await
}

/// `user` reads the terms and their acceptance of them (ACCOUNTS-032).
pub async fn read(api: &Api, user: &SignedIn) -> Response {
    api.get("/v1/users/me/terms")
        .bearer(&user.access)
        .send()
        .await
}

/// `user` accepts `version` of the terms (ACCOUNTS-033).
pub async fn accept(api: &Api, user: &SignedIn, version: &str) -> Response {
    api.post("/v1/users/me/terms/accept", &json!({ "version": version }))
        .bearer(&user.access)
        .send()
        .await
}

/// Records, as the owner of the schema, that the user `user_id` accepted `version` `days` days
/// ago.
pub async fn accepted(api: &Api, user_id: &str, version: &str, days: u32) {
    api.database()
        .owner_executes(&format!(
            "INSERT INTO terms_acceptances (user_id, version, created_at) \
             VALUES ('{user_id}', '{version}', now() - interval '{days} days')"
        ))
        .await;
}
