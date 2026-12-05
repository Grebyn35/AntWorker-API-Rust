//! Builders of second factors, through the API's own routes, or, for more apps than a test sets
//! up one by one, through the `owner` connection (TEST-09), the requests that take a second
//! factor's code beside another proof, and the codes of an authenticator app, computed as an app
//! computes them, by the database's clock (AUTH-057).

use platform::encryption::{Binding, Keyring};
use serde_json::{Value, json};

use super::{
    Api, Options, TestDatabase,
    api::Response,
    users::{PASSWORD, SignedIn},
};

/// The API of a deployment that requires a second factor of every account (ADR-0133).
pub async fn requiring() -> Api {
    Api::with(Options::default().set("SECOND_FACTOR_REQUIRED", true)).await
}

/// An authenticator app that a test set up for a user: its secret in base32, and the recovery
/// codes that its confirmation returned, in groups.
pub struct App {
    pub secret: String,
    pub recovery_codes: Vec<String>,
}

/// The seconds since the Unix epoch, by the database's clock, as the API's check reads them.
async fn now(api: &Api) -> u64 {
    api.database()
        .owner_reads("SELECT floor(extract(epoch FROM now()))::int8::text")
        .await
        .remove(0)
        .parse()
        .unwrap()
}

/// The code that an app with `secret`, in base32, shows now, by the database's clock.
pub async fn code(api: &Api, secret: &str) -> String {
    code_at(secret, now(api).await)
}

/// The code that an app with `secret`, in base32, shows at `at`, seconds since the Unix epoch.
pub fn code_at(secret: &str, at: u64) -> String {
    let bytes = data_encoding::BASE32_NOPAD
        .decode(secret.as_bytes())
        .expect("a secret in base32");
    let bytes: [u8; 20] = bytes.try_into().expect("a secret of 20 bytes");
    totp_rs::Builder::new()
        .with_algorithm(totp_rs::Algorithm::SHA1)
        .with_digits(6)
        .with_skew(0)
        .with_step_duration(30)
        .with_secret(totp_rs::Secret::new_stack(bytes))
        .build()
        .expect("an app's parameters")
        .generate(at)
        .to_string()
}

/// A code of 6 digits that isn't `code`.
pub fn other_code(code: &str) -> String {
    let first = if code.starts_with('9') { '8' } else { '9' };
    format!("{first}{}", &code[1..])
}

/// Starts a setup of an app for `user`, whose session proved their password just before.
pub async fn start_setup(api: &Api, user: &SignedIn) -> Response {
    api.request(http::Method::POST, "/v1/users/me/second-factors/totp/setup")
        .bearer(&user.access)
        .send()
        .await
}

/// Confirms `user`'s setup with `code`.
pub async fn confirm(api: &Api, user: &SignedIn, code: &str) -> Response {
    api.post(
        "/v1/users/me/second-factors/totp/setup/confirm",
        &json!({ "code": code }),
    )
    .bearer(&user.access)
    .send()
    .await
}

/// Reads `user`'s second factors.
pub async fn read(api: &Api, user: &SignedIn) -> Response {
    api.get("/v1/users/me/second-factors")
        .bearer(&user.access)
        .send()
        .await
}

/// Asks for new recovery codes for `user`.
pub async fn new_codes(api: &Api, user: &SignedIn) -> Response {
    api.request(
        http::Method::POST,
        "/v1/users/me/second-factors/recovery-codes",
    )
    .bearer(&user.access)
    .send()
    .await
}

/// Removes `user`'s app.
pub async fn remove(api: &Api, user: &SignedIn) -> Response {
    api.request(http::Method::DELETE, "/v1/users/me/second-factors/totp")
        .bearer(&user.access)
        .send()
        .await
}

/// Sets up and confirms an app for `user`, whose session proved their password within the last
/// 5 minutes, as a registration's has, then forgets the step that the confirmation used, so the
/// app's next code works at once, rather than in the next step (AUTH-057).
pub async fn add_app(api: &Api, user: &SignedIn) -> App {
    let setup = start_setup(api, user).await;
    assert_eq!(setup.status, 200, "{}", setup.json());
    let secret = setup.json()["secret"].as_str().unwrap().to_owned();
    let confirmed = confirm(api, user, &code(api, &secret).await).await;
    assert_eq!(confirmed.status, 200, "{}", confirmed.json());
    forget_steps(api, &user.user_id).await;
    let recovery_codes = confirmed.json()["recovery_codes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|code| code.as_str().unwrap().to_owned())
        .collect();
    App {
        secret,
        recovery_codes,
    }
}

/// Makes `user_id`'s app one that accepted no step since an hour ago, through the `owner`
/// connection, so a test checks the app's codes again without waiting for the next step.
pub async fn forget_steps(api: &Api, user_id: &str) {
    api.database()
        .owner_executes(&format!(
            "UPDATE totp_factors SET last_used_step = last_used_step - 120 \
             WHERE user_id = '{user_id}'"
        ))
        .await;
}

/// Gives each of `users`, by their IDs, an app with a secret of its own, which the current key of
/// the ring `keys`, listed as `ENCRYPTION_KEYS` lists them, seals, bound to the app's row as a
/// confirmation of a setup binds it, through the `owner` connection, in one statement, so a test
/// has more of them than a batch of the code takes (AUTH-066).
pub async fn apps_sealed_by(db: &TestDatabase, users: &[String], keys: &str) {
    let ring = Keyring::parse(keys, None).unwrap();
    let rows: Vec<String> = users
        .iter()
        .zip(1_u128..)
        .map(|(user, n)| {
            let id = uuid::Uuid::from_u128(n);
            let binding = Binding::new("totp_factors", "secret", id);
            let mut secret = [0_u8; 20];
            secret[..16].copy_from_slice(&n.to_be_bytes());
            let sealed = ring.seal(&binding, &secret).unwrap();
            let bytes = super::hex(&sealed.bytes);
            format!(
                "('{id}', '{user}', {}, decode('{bytes}', 'hex'), 0)",
                sealed.version
            )
        })
        .collect();
    db.owner_executes(&format!(
        "INSERT INTO totp_factors (id, user_id, key_version, secret, last_used_step) VALUES {}",
        rows.join(", ")
    ))
    .await;
}

/// Signs `email` in with [`PASSWORD`], for an account with an app, and returns the challenge.
pub async fn challenge(api: &Api, email: &str) -> String {
    let response = super::users::sign_in(api, email, PASSWORD).await;
    assert_eq!(response.status, 200, "{}", response.json());
    response.json()["challenge"].as_str().unwrap().to_owned()
}

/// Registers `email`, with an app and a sign-in of the account's that waits for its second
/// factor, and returns the user.
pub async fn with_a_challenge(api: &Api, email: &str) -> SignedIn {
    let user = super::users::register(api, email).await;
    add_app(api, &user).await;
    challenge(api, email).await;
    user
}

/// The rows of the app, the recovery codes, the sign-in challenges and the sessions that
/// `filter`, a `WHERE` clause or nothing, keeps, each as its table's name and its ID.
pub async fn second_factor_rows(api: &Api, filter: &str) -> Vec<String> {
    let mut rows = Vec::new();
    for table in [
        "totp_factors",
        "recovery_codes",
        "sign_in_challenges",
        "sessions",
    ] {
        let sql = format!("SELECT '{table} ' || id FROM {table} {filter} ORDER BY id");
        rows.extend(super::api::reads(api, &sql).await);
    }
    rows
}

/// The events of a change of a user's second factors, in the order they committed: each as its
/// name, the user whose streams it goes to, and the user that its payload names (AUTH-110).
pub async fn changes_told(api: &Api) -> Vec<String> {
    super::api::reads(
        api,
        "SELECT name || ' ' || user_id || ' ' || (payload->>'user_id') FROM events \
         WHERE name IN ('second_factor.enabled', 'second_factor.removed', 'recovery_codes.issued') \
         ORDER BY position",
    )
    .await
}

/// Completes the sign-in of `challenge` with `body`'s code, and returns the response.
pub async fn complete(api: &Api, challenge: &str, body: Value) -> Response {
    let mut body = body;
    body["challenge"] = json!(challenge);
    api.post("/v1/sessions/second-factor", &body).send().await
}

/// Re-authenticates `user` with `body`.
pub async fn reauthenticate(api: &Api, user: &SignedIn, body: &Value) -> Response {
    api.post("/v1/users/me/sessions/current/reauthenticate", body)
        .bearer(&user.access)
        .send()
        .await
}

/// Changes `user`'s password with `body`.
pub async fn change_password(api: &Api, user: &SignedIn, body: Value) -> Response {
    api.post("/v1/users/me/password/change", &body)
        .bearer(&user.access)
        .send()
        .await
}
