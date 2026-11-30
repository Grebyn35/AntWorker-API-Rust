//! Resetting a forgotten password with a code sent to the account's address, and changing the
//! password with the current one (the auth spec's "Password reset" and "Changing the password",
//! AUTH-034 to AUTH-041, AUTH-098).

use serde_json::{Value, json};

use crate::support::{
    Api, Options, answer_while_holding,
    api::Response,
    closed_port, execute_on, limited_while_holding, mailbox,
    password_reset::{ask, code_sent},
    queries_wait_on_locks, query_waits_on_a_lock, second_factors, streams,
    users::{self, SignedIn},
    verification, with_fields,
};

/// The new password of the tests' resets and changes.
const NEW_PASSWORD: &str = "lantern-orchard-58-brisk";

/// Confirms a reset of `email`'s password with `code`, to [`NEW_PASSWORD`].
async fn confirm(api: &Api, email: &str, code: &str) -> Response {
    api.post(
        "/v1/password-resets/confirm",
        &json!({ "email": email, "code": code, "password": NEW_PASSWORD }),
    )
    .send()
    .await
}

/// The entries of `user_id`'s log, the oldest first: each one's action, actor, resource type,
/// resource ID and details, which SEC-18's check asks each action's test to assert.
async fn log(api: &Api, user_id: &str) -> Vec<String> {
    api.database()
        .owner_reads(&format!(
            "SELECT action || ' ' || coalesce(actor_user_id::text, '-') || ' ' || resource_type \
             || ' ' || coalesce(resource_id::text, '-') || ' ' || details::text \
             FROM audit_entries WHERE user_id = '{user_id}' ORDER BY id"
        ))
        .await
}

/// The ID of `user_id`'s password identity.
async fn identity(api: &Api, user_id: &str) -> String {
    api.database()
        .owner_reads(&format!(
            "SELECT id::text FROM identities WHERE user_id = '{user_id}'"
        ))
        .await
        .remove(0)
}

/// `body` without its trace ID, which differs between any two responses.
fn without_trace(mut body: Value) -> Value {
    body.as_object_mut().unwrap().remove("trace_id");
    body
}

#[tokio::test]
async fn auth_034_asking_enqueues_the_reset_code_s_job_for_the_account_and_answers_202() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;

    let asked = ask(&api, &address).await;

    assert_eq!(asked.status, 202);
    assert!(asked.body.is_empty());
    assert_eq!(
        api.database().owner_reads("SELECT kind || ' ' || coalesce(user_id::text, '-') || ' ' || payload::text FROM jobs"
        )
        .await,
        [format!(
            "auth.send_verification_code {} {{\"purpose\": \"password_reset\"}}",
            ada.user_id
        )]
    );
    assert_eq!(code_sent(&api, &address).await.len(), 19);
}

#[tokio::test]
async fn auth_034_an_address_that_no_account_holds_gets_the_same_answer_and_the_same_job_for_no_one()
 {
    let api = Api::new().await;
    let address = mailbox::address("nobody");

    let asked = ask(&api, &address).await;

    assert_eq!(asked.status, 202);
    assert!(asked.body.is_empty());
    assert_eq!(
        api.database().owner_reads("SELECT kind || ' ' || coalesce(user_id::text, '-') || ' ' || payload::text FROM jobs"
        )
        .await,
        ["auth.send_verification_code - {\"purpose\": \"password_reset\"}"]
    );
}

#[tokio::test]
async fn auth_034_a_request_that_met_the_account_s_deletion_enqueues_its_job_for_no_one() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;
    let db = api.database();
    // A deletion of the account that holds the user's row.
    let mut deletion = db
        .holding(&format!("DELETE FROM users WHERE id = '{}'", ada.user_id))
        .await;

    let asking = {
        let (api, address) = (api.clone(), address.clone());
        tokio::spawn(async move { ask(&api, &address).await })
    };
    queries_wait_on_locks(db, 1).await;
    execute_on(&mut deletion, "COMMIT").await;
    let asked = asking.await.unwrap();

    // The request held the account's row for its job, and found none once the deletion was in.
    assert_eq!(asked.status, 202);
    assert_eq!(
        db.owner_reads(
            "SELECT kind || ' ' || coalesce(user_id::text, '-') || ' ' || payload::text FROM jobs"
        )
        .await,
        ["auth.send_verification_code - {\"purpose\": \"password_reset\"}"]
    );
}

#[tokio::test]
async fn auth_034_an_account_without_a_password_gets_a_reset_code() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    users::without_password(api.database(), &address).await;

    assert_eq!(ask(&api, &address).await.status, 202);

    assert_eq!(code_sent(&api, &address).await.len(), 19);
}

#[tokio::test]
async fn auth_034_a_request_whose_email_isn_t_an_address_answers_400_at_email() {
    let api = Api::new().await;

    let refused = api
        .post_raw("/v1/password-resets", &json!({ "email": "ada" }))
        .send()
        .await;

    assert_eq!(
        refused.refused_fields(),
        [("/email".to_owned(), "invalid_email".to_owned())]
    );
    assert!(
        api.database()
            .owner_reads("SELECT kind FROM jobs")
            .await
            .is_empty()
    );
}

#[tokio::test]
async fn auth_034_with_email_off_asking_answers_503_once_its_body_converts() {
    let api = Api::without_email().await;
    users::register(&api, "ada@example.com").await;

    let asked = ask(&api, "ada@example.com").await;
    let malformed = api
        .post_raw("/v1/password-resets", &json!({ "email": "not an address" }))
        .send()
        .await;

    assert_eq!(asked.status, 503);
    assert_eq!(asked.json()["code"], "request.feature_disabled");
    assert_eq!(malformed.status, 400);
    assert!(
        api.database()
            .owner_reads("SELECT kind FROM jobs")
            .await
            .is_empty()
    );
}

#[tokio::test]
async fn auth_035_asking_counts_in_a_bucket_of_the_address_before_it_enqueues_anything() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    users::register(&api, &address).await;

    let mut statuses = Vec::new();
    for _ in 0..3 {
        statuses.push(ask(&api, &address).await.status);
    }
    let refused = ask(&api, &address.to_uppercase()).await;
    let other = ask(&api, &mailbox::address("grace")).await;

    assert_eq!(statuses, [202, 202, 202]);
    assert_eq!(refused.status, 429);
    assert_eq!(refused.json()["code"], "request.rate_limited");
    assert!(
        refused
            .header("ratelimit-policy")
            .starts_with("\"reset_email\";q=3;w=600")
    );
    assert_eq!(other.status, 202);
    assert_eq!(
        api.database()
            .owner_reads("SELECT count(*)::text FROM jobs")
            .await,
        ["4"],
        "the refused request enqueued nothing"
    );
}

#[tokio::test]
async fn auth_035_asking_beyond_the_limit_answers_429_before_it_reads_the_account() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    users::register(&api, &address).await;
    for _ in 0..3 {
        assert_eq!(ask(&api, &address).await.status, 202);
    }

    // Held against every read of an account.
    limited_while_holding(
        api.database(),
        "LOCK TABLE users IN ACCESS EXCLUSIVE MODE",
        ask(&api, &address),
    )
    .await;
}

#[tokio::test]
async fn auth_035_requests_for_resets_fill_neither_bucket_of_codes_that_prove_an_address() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register_unverified(&api, &address).await;
    for _ in 0..3 {
        assert_eq!(ask(&api, &address).await.status, 202);
    }

    let asked = verification::ask(&api, &ada).await;

    assert_eq!(asked.status, 202);
}

#[tokio::test]
async fn auth_035_requests_for_resets_and_registrations_of_an_address_count_apart() {
    let api = Api::new().await;
    let registered = mailbox::address("ada");
    let fresh = mailbox::address("grace");
    // The first registers; the next two count too, and answer that the address is in use.
    users::register(&api, &registered).await;
    for _ in 0..2 {
        let again = api
            .post("/v1/users", &users::registration(&registered))
            .send()
            .await;
        assert_eq!(again.status, 409);
    }
    for _ in 0..3 {
        assert_eq!(ask(&api, &fresh).await.status, 202);
    }

    let asked = ask(&api, &registered).await;
    let registration = api
        .post("/v1/users", &users::registration(&fresh))
        .send()
        .await;

    assert_eq!(asked.status, 202, "registrations fill no bucket of resets");
    assert_eq!(
        registration.status, 201,
        "resets fill no bucket of registrations"
    );
}

#[tokio::test]
async fn auth_036_the_job_stores_only_the_reset_code_s_hmac_and_sends_the_code() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;
    ask(&api, &address).await;

    let code = code_sent(&api, &address).await;

    let stored = api
        .database()
        .owner_reads(
            "SELECT purpose || ' ' || encode(code_hash, 'hex') || ' ' \
         || (expires_at - created_at)::text FROM verification_codes",
        )
        .await;
    assert_eq!(stored.len(), 1);
    let fields: Vec<&str> = stored[0].split(' ').collect();
    assert_eq!(fields[0], "password_reset");
    assert_eq!(fields[1].len(), 64);
    assert!(!fields[1].contains(&code.replace('-', "").to_lowercase()));
    assert_eq!(
        fields[1],
        verification::code_hash(
            &ada.user_id,
            "password_reset",
            &address,
            &code.replace('-', "")
        )
    );
    assert_eq!(fields[2], "00:10:00");
    let id = api
        .database()
        .owner_reads("SELECT id::text FROM verification_codes")
        .await
        .remove(0);
    assert_eq!(
        log(&api, &ada.user_id).await.last().unwrap(),
        &format!("password_reset_code.issued - verification_code {id} {{}}")
    );
    assert!(
        api.database()
            .owner_reads("SELECT kind FROM jobs")
            .await
            .is_empty()
    );
    let email = &mailbox::to(&address).await[0];
    assert_eq!(email.subject, "Your AntWorker password reset code");
}

#[tokio::test]
async fn auth_036_a_newer_reset_code_leaves_the_one_before_it_working() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    users::register(&api, &address).await;
    ask(&api, &address).await;
    let first = code_sent(&api, &address).await;
    ask(&api, &address).await;
    let second = code_sent(&api, &address).await;

    assert_ne!(first, second);
    assert_eq!(
        api.database()
            .owner_reads("SELECT count(*)::text FROM verification_codes")
            .await,
        ["2"]
    );
    assert_eq!(confirm(&api, &address, &first).await.status, 204);
    // The reset deleted every reset code of the account.
    assert_eq!(confirm(&api, &address, &second).await.status, 401);
}

#[tokio::test]
async fn auth_036_issuing_a_reset_code_deletes_the_account_s_codes_that_expired() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    users::register(&api, &address).await;
    ask(&api, &address).await;
    api.run_jobs().await;
    ask(&api, &address).await;
    api.run_jobs().await;
    // The first code's 10 minutes pass.
    let first = api
        .database()
        .owner_reads("SELECT id::text FROM verification_codes ORDER BY id LIMIT 1")
        .await
        .remove(0);
    api.database()
        .owner_executes(&format!(
            "UPDATE verification_codes SET expires_at = now() - interval '1 second' \
             WHERE id = '{first}'"
        ))
        .await;

    ask(&api, &address).await;
    api.run_jobs().await;

    let left = api
        .database()
        .owner_reads("SELECT id::text FROM verification_codes")
        .await;
    assert_eq!(left.len(), 2);
    assert!(!left.contains(&first));
}

#[tokio::test]
async fn auth_036_a_run_for_no_one_issues_nothing() {
    let api = Api::new().await;
    let address = mailbox::address("nobody");
    ask(&api, &address).await;

    assert_eq!(api.run_jobs().await, 1);

    assert!(
        api.database()
            .owner_reads("SELECT id::text FROM verification_codes")
            .await
            .is_empty()
    );
    assert!(
        api.database()
            .owner_reads("SELECT id::text FROM audit_entries")
            .await
            .is_empty()
    );
    assert!(mailbox::to(&address).await.is_empty());
}

#[tokio::test]
async fn auth_036_an_attempt_after_a_failed_send_issues_a_code_of_its_own_beside_the_first() {
    let address = mailbox::address("ada");
    let unreachable = closed_port();
    let failing = Api::with(Options::default().set("SMTP_PORT", unreachable.port())).await;
    users::register(&failing, &address).await;
    ask(&failing, &address).await;
    assert_eq!(failing.run_jobs().await, 1);
    assert_eq!(
        failing
            .database()
            .owner_reads("SELECT state::text || ' ' || attempts FROM jobs")
            .await,
        ["waiting 1"]
    );
    // The next attempt, on a replica that reaches the mail server.
    failing
        .database()
        .owner_executes("UPDATE jobs SET run_at = now()")
        .await;
    let reaching = failing.instance(Options::default()).await;

    assert_eq!(reaching.run_jobs().await, 1);

    assert_eq!(
        failing
            .database()
            .owner_reads(
                "SELECT count(*)::text || ' ' || (SELECT count(*) FROM audit_entries \
                 WHERE action = 'password_reset_code.issued') FROM verification_codes"
            )
            .await,
        ["2 2"]
    );
    assert_eq!(mailbox::to(&address).await.len(), 1);
    let code = code_sent(&reaching, &address).await;
    assert_eq!(confirm(&reaching, &address, &code).await.status, 204);
}

#[tokio::test]
async fn auth_036_a_reset_code_leaves_the_account_s_verification_code_in_place() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register_unverified(&api, &address).await;
    ask(&api, &address).await;

    assert_eq!(api.run_jobs().await, 2);

    assert_eq!(
        api.database()
            .owner_reads("SELECT purpose::text FROM verification_codes ORDER BY purpose")
            .await,
        ["email_verification", "password_reset"]
    );
    let sent = mailbox::to(&address)
        .await
        .into_iter()
        .find(|email| email.subject.contains("verification code"))
        .unwrap();
    let digits = mailbox::digits_code_in(&sent.text).unwrap();
    let confirmed = verification::confirm(&api, &ada, &digits).await;
    assert_eq!(confirmed.status, 200);
}

#[tokio::test]
async fn auth_036_a_run_for_an_account_that_is_gone_issues_nothing() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;
    ask(&api, &address).await;
    api.database()
        .owner_executes(&format!("DELETE FROM users WHERE id = '{}'", ada.user_id))
        .await;

    assert_eq!(api.run_jobs().await, 1);

    assert!(
        api.database()
            .owner_reads("SELECT id::text FROM verification_codes")
            .await
            .is_empty()
    );
    assert!(mailbox::to(&address).await.is_empty());
}

#[tokio::test]
async fn auth_036_a_run_on_a_replica_with_email_off_issues_nothing() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    users::register(&api, &address).await;
    ask(&api, &address).await;
    let off = api.instance(Options::email_off()).await;

    assert_eq!(off.run_jobs().await, 1);

    assert!(
        api.database()
            .owner_reads("SELECT id::text FROM verification_codes")
            .await
            .is_empty()
    );
    assert!(mailbox::to(&address).await.is_empty());
}

#[tokio::test]
async fn auth_037_the_code_resets_the_password_ends_every_session_and_starts_none() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;
    let other = users::new_session(&api, &address).await;
    let mut open = [
        streams::opened(&api, &ada).await,
        streams::opened(&api, &other).await,
    ];
    ask(&api, &address).await;
    let code = code_sent(&api, &address).await;
    let mut signals = api.database().signals().await;

    let reset = confirm(&api, &address, &code.to_lowercase().replace('-', " ")).await;

    assert_eq!(reset.status, 204);
    assert!(reset.body.is_empty());
    for session in [&ada, &other] {
        let refused = api.get("/v1/users/me").bearer(&session.access).send().await;
        assert_eq!(refused.status, 401);
    }
    assert_eq!(
        users::sign_in(&api, &address, users::PASSWORD).await.status,
        401
    );
    let mut sessions = [ada.session_id.clone(), other.session_id.clone()];
    sessions.sort();
    assert_eq!(signals.ended_sessions().await, sessions);
    for stream in &mut open {
        let (_, reason) = stream.closed().await;
        assert_eq!(reason, "session_ended");
    }
    assert!(
        api.database()
            .owner_reads("SELECT id::text FROM verification_codes")
            .await
            .is_empty()
    );
    // It starts no session.
    assert!(
        api.database()
            .owner_reads("SELECT id::text FROM sessions")
            .await
            .is_empty()
    );
    let entries = log(&api, &ada.user_id).await;
    let mut reset_entries: Vec<String> = entries
        .into_iter()
        .skip_while(|entry| !entry.starts_with("password_reset_code.issued"))
        .skip(1)
        .take(3)
        .collect();
    let reset = reset_entries.pop().unwrap();
    reset_entries.sort();
    let mut ended = [
        format!("session.ended - session {} {{}}", ada.session_id),
        format!("session.ended - session {} {{}}", other.session_id),
    ];
    ended.sort();
    assert_eq!(reset_entries, ended);
    assert_eq!(
        reset,
        format!(
            "password.reset - identity {} {{}}",
            identity(&api, &ada.user_id).await
        )
    );
    let signed_in = users::sign_in(&api, &address, NEW_PASSWORD).await;
    assert_eq!(signed_in.status, 201);
}

#[tokio::test]
async fn auth_037_a_reset_proves_the_address_of_an_account_that_hadn_t() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register_unverified(&api, &address).await;
    ask(&api, &address).await;
    let code = code_sent(&api, &address).await;

    assert_eq!(confirm(&api, &address, &code).await.status, 204);

    assert_eq!(
        api.database()
            .owner_reads(&format!(
                "SELECT email_verified::text FROM users WHERE id = '{}'",
                ada.user_id
            ))
            .await,
        ["true"]
    );
    let entries = log(&api, &ada.user_id).await;
    assert!(entries.contains(&format!("email.verified - user {} {{}}", ada.user_id)));
    let signed_in = users::sign_in(&api, &address, NEW_PASSWORD).await;
    assert_eq!(signed_in.json()["email_verification_required"], false);
}

#[tokio::test]
async fn auth_037_a_reset_sets_the_first_password_of_an_account_without_one() {
    let api = Api::new().await;
    let address = mailbox::address("owner");
    users::without_password(api.database(), &address).await;
    ask(&api, &address).await;
    let code = code_sent(&api, &address).await;

    assert_eq!(confirm(&api, &address, &code).await.status, 204);

    assert_eq!(
        api.database()
            .owner_reads("SELECT method::text FROM identities")
            .await,
        ["password"]
    );
    assert_eq!(
        users::sign_in(&api, &address, NEW_PASSWORD).await.status,
        201
    );
}

#[tokio::test]
async fn auth_037_a_reset_code_resets_the_password_once() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    users::register(&api, &address).await;
    ask(&api, &address).await;
    let code = code_sent(&api, &address).await;
    assert_eq!(confirm(&api, &address, &code).await.status, 204);

    let again = confirm(&api, &address, &code).await;

    assert_eq!(again.status, 401);
    assert_eq!(again.json()["code"], "auth.invalid_reset_code");
}

#[tokio::test]
async fn auth_037_of_two_that_confirm_one_code_at_once_only_one_resets_the_password() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;
    ask(&api, &address).await;
    let code = code_sent(&api, &address).await;
    // The first confirmation, which locks the user's row and claims the code, as a confirmation
    // does, held open while the second runs.
    let mut first = api
        .database()
        .holding(&format!(
            "SELECT 1 FROM users WHERE id = '{0}' FOR NO KEY UPDATE;
            DELETE FROM verification_codes WHERE user_id = '{0}'",
            ada.user_id
        ))
        .await;

    let second = tokio::spawn({
        let api = api.clone();
        let address = address.clone();
        async move { confirm(&api, &address, &code).await }
    });
    crate::support::queries_wait_on_locks(api.database(), 1).await;
    crate::support::execute_on(&mut first, "COMMIT").await;
    let answered = second.await.unwrap();

    assert_eq!(answered.status, 401);
    assert_eq!(answered.json()["code"], "auth.invalid_reset_code");
    let entries = log(&api, &ada.user_id).await;
    assert!(
        !entries
            .iter()
            .any(|entry| entry.starts_with("password.reset "))
    );
    assert_eq!(
        users::sign_in(&api, &address, users::PASSWORD).await.status,
        201
    );
}

#[tokio::test]
async fn sec_05_a_wrong_reset_code_answers_401_while_another_transaction_holds_the_account() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;
    ask(&api, &address).await;
    let wrong = mailbox::other_grouped_code(&code_sent(&api, &address).await);

    // Held as a confirmation whose code matched holds it until it commits.
    let answer = answer_while_holding(
        api.database(),
        &format!(
            "SELECT 1 FROM users WHERE id = '{}' FOR NO KEY UPDATE",
            ada.user_id
        ),
        confirm(&api, &address, &wrong),
    )
    .await;

    assert_eq!(answer.status, 401, "{}", answer.json());
    assert_eq!(answer.json()["code"], "auth.invalid_reset_code");
}

#[tokio::test]
async fn auth_038_a_wrong_code_whose_account_a_deletion_takes_before_its_record_answers_401() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;
    ask(&api, &address).await;
    let wrong = mailbox::other_grouped_code(&code_sent(&api, &address).await);
    let db = api.database();
    // Held as a deletion of the account holds it, before it deletes the row.
    let mut deleting = db
        .holding(&format!(
            "SELECT 1 FROM users WHERE id = '{}' FOR UPDATE",
            ada.user_id
        ))
        .await;

    let confirming = {
        let (api, address) = (api.clone(), address.clone());
        tokio::spawn(async move { confirm(&api, &address, &wrong).await })
    };
    // The confirmation compared the codes, and its record waits for the account's row.
    query_waits_on_a_lock(db, "INSERT INTO audit_entries").await;
    execute_on(
        &mut deleting,
        &format!("DELETE FROM users WHERE id = '{}'", ada.user_id),
    )
    .await;
    execute_on(&mut deleting, "COMMIT").await;
    let answer = confirming.await.unwrap();

    assert_eq!(answer.status, 401, "{}", answer.json());
    assert_eq!(answer.json()["code"], "auth.invalid_reset_code");
}

#[tokio::test]
async fn auth_038_an_unknown_address_a_missing_code_an_expired_one_and_a_wrong_one_answer_alike() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let grace_address = mailbox::address("grace");
    let no_code_address = mailbox::address("hopper");
    let ada = users::register(&api, &address).await;
    let grace = users::register(&api, &grace_address).await;
    let no_code = users::register(&api, &no_code_address).await;
    ask(&api, &address).await;
    let code = code_sent(&api, &address).await;
    ask(&api, &grace_address).await;
    let grace_code = code_sent(&api, &grace_address).await;
    api.database()
        .owner_executes(&format!(
            "UPDATE verification_codes SET expires_at = now() - interval '1 second' \
             WHERE user_id = '{}'",
            grace.user_id
        ))
        .await;

    let unknown = confirm(&api, &mailbox::address("nobody"), &code).await;
    let missing = confirm(&api, &no_code_address, &code).await;
    let expired = confirm(&api, &grace_address, &grace_code).await;
    let wrong = confirm(&api, &address, &mailbox::other_grouped_code(&code)).await;

    let first = without_trace(unknown.json());
    assert_eq!(unknown.status, 401);
    assert_eq!(first["code"], "auth.invalid_reset_code");
    for answer in [&missing, &expired, &wrong] {
        assert_eq!(answer.status, 401);
        assert_eq!(without_trace(answer.json()), first);
    }
    for user in [&ada, &grace, &no_code] {
        assert_eq!(
            log(&api, &user.user_id).await.last().unwrap(),
            &format!("password_reset.failed - user {} {{}}", user.user_id)
        );
    }
    assert_eq!(confirm(&api, &address, &code).await.status, 204);
}

#[tokio::test]
async fn auth_038_an_unknown_address_and_a_wrong_code_hash_the_password_before_they_answer() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    users::register(&api, &address).await;
    ask(&api, &address).await;
    let code = code_sent(&api, &address).await;
    let unknown = mailbox::address("nobody");
    let wrong = mailbox::other_grouped_code(&code);
    // Every turn of the CPU-heavy work, which a hash waits for.
    let turns = api.every_turn().await;

    let mut confirming = Vec::new();
    for (email, code) in [(&unknown, &code), (&address, &wrong)] {
        let call = {
            let (api, email, code) = (api.clone(), email.clone(), code.clone());
            tokio::spawn(async move { confirm(&api, &email, &code).await })
        };
        // It waits for a turn, to hash its password, or it answers.
        while api.workers().waiting() < confirming.len() + 1 && !call.is_finished() {
            tokio::task::yield_now().await;
        }
        assert_eq!(
            api.workers().waiting(),
            confirming.len() + 1,
            "{email}: the confirmation waits to hash its password"
        );
        confirming.push(call);
    }

    drop(turns);
    for call in confirming {
        let answer = call.await.unwrap();
        assert_eq!(answer.status, 401);
        assert_eq!(answer.json()["code"], "auth.invalid_reset_code");
    }
}

#[tokio::test]
async fn sec_05_a_wrong_reset_code_makes_the_same_keyed_hashes_whether_an_account_holds_the_address_or_not()
 {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let no_code_address = mailbox::address("hopper");
    users::register(&api, &address).await;
    users::register(&api, &no_code_address).await;
    // Two reset codes, each of which a check of a code compares.
    ask(&api, &address).await;
    code_sent(&api, &address).await;
    ask(&api, &address).await;
    let wrong = mailbox::other_grouped_code(&code_sent(&api, &address).await);
    let unknown = mailbox::address("nobody");

    let mut checks = Vec::new();
    for email in [&unknown, &no_code_address, &address] {
        let before = api.keyed_hashes();
        let status = confirm(&api, email, &wrong).await.status;
        checks.push((status, api.keyed_hashes() - before));
    }

    // The checks make keyed hashes, so that their counts compare their work.
    assert!(checks[0].1 > 0, "{checks:?}");
    for (status, hashes) in &checks {
        assert_eq!(*status, 401);
        assert_eq!(*hashes, checks[0].1, "{checks:?}");
    }
}

#[tokio::test]
async fn auth_038_a_malformed_address_code_and_password_answer_400_with_every_field() {
    let api = Api::new().await;

    let refused = api
        .post_raw(
            "/v1/password-resets/confirm",
            &json!({ "email": "ada", "code": "7KQM-2XWD-9RTB-H4NU", "password": "password1" }),
        )
        .send()
        .await;

    assert_eq!(
        refused.refused_fields(),
        [
            ("/email", "invalid_email"),
            ("/code", "invalid_code"),
            ("/password", "breached")
        ]
        .map(|(field, code)| (field.to_owned(), code.to_owned()))
    );
}

#[tokio::test]
async fn auth_038_with_email_off_a_confirmation_whose_body_converts_answers_503() {
    let api = Api::without_email().await;

    let converted = confirm(&api, "ada@example.com", "7KQM-2XWD-9RTB-H4NP").await;
    let malformed = api
        .post_raw(
            "/v1/password-resets/confirm",
            &json!({ "email": "ada@example.com", "code": "7KQM", "password": NEW_PASSWORD }),
        )
        .send()
        .await;

    assert_eq!(converted.status, 503);
    assert_eq!(converted.json()["code"], "request.feature_disabled");
    assert_eq!(malformed.status, 400);
}

#[tokio::test]
async fn auth_039_confirmations_count_per_email_from_each_client_address_before_any_work() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;
    ask(&api, &address).await;
    let code = code_sent(&api, &address).await;
    let wrong = mailbox::other_grouped_code(&code);
    let from = |peer: &'static str, code: String| {
        let api = api.clone();
        let address = address.clone();
        async move {
            api.post(
                "/v1/password-resets/confirm",
                &json!({ "email": address, "code": code, "password": NEW_PASSWORD }),
            )
            .from(peer)
            .send()
            .await
        }
    };

    let mut statuses = Vec::new();
    for _ in 0..5 {
        statuses.push(from("[2001:db8:1:2::1]:50000", wrong.clone()).await.status);
    }
    // Every turn of the CPU-heavy work, which a hash waits for.
    let turns = api.every_turn().await;
    let refusing = tokio::spawn(from("[2001:db8:1:2::2]:50000", code.clone()));
    // It answers, or it waits for a turn, to hash its password.
    while api.workers().waiting() == 0 && !refusing.is_finished() {
        tokio::task::yield_now().await;
    }
    let hashing = api.workers().waiting();
    drop(turns);
    let refused = refusing.await.unwrap();
    let elsewhere = from("[2001:db8:1:3::1]:50000", code.clone()).await;

    assert_eq!(statuses, [401; 5]);
    assert_eq!(hashing, 0, "the refused confirmation hashed no password");
    assert_eq!(refused.status, 429, "the same /64");
    assert_eq!(refused.json()["code"], "request.rate_limited");
    assert!(
        refused
            .header("ratelimit-policy")
            .starts_with("\"reset_check\";q=5;w=900")
    );
    let failures = log(&api, &ada.user_id)
        .await
        .iter()
        .filter(|entry| entry.starts_with("password_reset.failed"))
        .count();
    assert_eq!(failures, 5, "the refused confirmation read nothing");
    assert_eq!(
        elsewhere.status, 204,
        "no count of the email from every address"
    );
}

#[tokio::test]
async fn auth_040_changing_sets_the_password_ends_the_other_sessions_and_keeps_the_caller_s() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;
    let others = [
        users::new_session(&api, &address).await,
        users::new_session(&api, &address).await,
    ];
    let before = users::current(&api, &ada.access).await.json()["authenticated_at"].clone();
    let mut signals = api.database().signals().await;

    let changed = users::change_password(&api, &ada, users::PASSWORD, NEW_PASSWORD).await;

    assert_eq!(changed.status, 200);
    // It answers the caller's session, with the new tokens that the proof gave it (AUTH-095).
    let renewed = SignedIn::from(&changed);
    assert_eq!(renewed.session_id, ada.session_id);
    for other in &others {
        let refused = api.get("/v1/users/me").bearer(&other.access).send().await;
        assert_eq!(refused.status, 401);
    }
    let session = users::current(&api, &renewed.access).await;
    assert_eq!(session.status, 200);
    assert_eq!(
        session.json()["authenticated_at"],
        changed.json()["authenticated_at"]
    );
    assert!(session.json()["authenticated_at"].as_str() > before.as_str());
    let mut ended: Vec<String> = others
        .iter()
        .map(|other| other.session_id.clone())
        .collect();
    ended.sort();
    assert_eq!(signals.ended_sessions().await, ended);
    let mut entries = log(&api, &ada.user_id).await;
    let changed_entry = entries.pop().unwrap();
    let mut ended_entries = entries.split_off(entries.len() - 2);
    ended_entries.sort();
    assert_eq!(
        ended_entries,
        ended
            .iter()
            .map(|session| format!("session.ended {} session {session} {{}}", ada.user_id))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        changed_entry,
        format!(
            "password.changed {} identity {} {{}}",
            ada.user_id,
            identity(&api, &ada.user_id).await
        )
    );
    assert_eq!(
        users::sign_in(&api, &address, users::PASSWORD).await.status,
        401
    );
    assert_eq!(
        users::sign_in(&api, &address, NEW_PASSWORD).await.status,
        201
    );
}

#[tokio::test]
async fn auth_046_a_change_and_a_reset_publish_the_end_of_each_session_they_end() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;
    let others = [
        users::new_session(&api, &address).await,
        users::new_session(&api, &address).await,
    ];

    let changed = users::change_password(&api, &ada, users::PASSWORD, NEW_PASSWORD).await;
    let after_change = users::session_events(&api, "session.ended").await;
    let again = users::sign_in(&api, &address, NEW_PASSWORD).await;
    let again = SignedIn::from(&again);
    ask(&api, &address).await;
    let code = code_sent(&api, &address).await;
    let reset = confirm(&api, &address, &code).await;

    assert_eq!(changed.status, 200);
    assert_eq!(reset.status, 204);
    // The change ends the other sessions alone, and the reset every session left.
    let mut ended: Vec<String> = others
        .iter()
        .map(|other| format!("{} {}", ada.user_id, other.session_id))
        .collect();
    ended.sort();
    assert_eq!(after_change, ended);
    ended.extend([
        format!("{} {}", ada.user_id, ada.session_id),
        format!("{} {}", ada.user_id, again.session_id),
    ]);
    ended.sort();
    assert_eq!(users::session_events(&api, "session.ended").await, ended);
}

#[tokio::test]
async fn auth_040_a_wrong_current_password_answers_403_and_changes_nothing_else() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;
    let other = users::new_session(&api, &address).await;

    let refused = users::change_password(&api, &ada, "not-the-password-77", NEW_PASSWORD).await;

    assert_eq!(refused.status, 403);
    assert_eq!(refused.json()["code"], "auth.wrong_password");
    assert_eq!(
        log(&api, &ada.user_id).await.last().unwrap(),
        &format!("password.check_failed {0} user {0} {{}}", ada.user_id)
    );
    let still = api.get("/v1/users/me").bearer(&other.access).send().await;
    assert_eq!(still.status, 200);
    assert_eq!(
        users::sign_in(&api, &address, users::PASSWORD).await.status,
        201
    );
}

#[tokio::test]
async fn auth_040_an_account_without_a_password_answers_403() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    users::without_its_password(api.database(), &ada.user_id).await;

    let refused = users::change_password(&api, &ada, users::PASSWORD, NEW_PASSWORD).await;

    assert_eq!(refused.status, 403);
    assert_eq!(refused.json()["code"], "auth.wrong_password");
    assert!(
        api.database()
            .owner_reads("SELECT id::text FROM identities")
            .await
            .is_empty()
    );
}

#[tokio::test]
async fn auth_040_an_account_without_a_password_verifies_a_hash_as_a_wrong_password_does() {
    let answers = users::checks_without_a_password(
        "/v1/users/me/password/change",
        |password| json!({ "current_password": password, "password": NEW_PASSWORD }),
    )
    .await;

    // A wrong password's, then a missing one's.
    for (status, code, verified) in answers {
        assert_eq!(status, 403);
        assert_eq!(code, "auth.wrong_password");
        assert_eq!(verified, 1);
    }
}

#[tokio::test]
async fn auth_040_a_refused_new_password_and_an_empty_current_one_answer_400_with_both_fields() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;

    let refused = api
        .post_raw(
            "/v1/users/me/password/change",
            &json!({ "current_password": "", "password": "AntWorker-rules-9" }),
        )
        .bearer(&ada.access)
        .send()
        .await;

    assert_eq!(
        refused.refused_fields(),
        [
            ("/current_password", "required"),
            ("/password", "context_word")
        ]
        .map(|(field, code)| (field.to_owned(), code.to_owned()))
    );
}

#[tokio::test]
async fn auth_022_a_change_counts_in_the_bucket_of_the_user_s_password_checks() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    for _ in 0..5 {
        let reauthenticated = users::reauthenticate(&api, &ada, "not-the-password-77").await;
        assert_eq!(reauthenticated.status, 403);
    }

    let refused = users::change_password(&api, &ada, users::PASSWORD, NEW_PASSWORD).await;

    assert_eq!(refused.status, 429);
    assert!(
        refused
            .header("ratelimit-policy")
            .starts_with("\"password_check\";q=5;w=900")
    );
}

#[tokio::test]
async fn auth_022_a_change_beyond_the_limit_answers_429_before_it_reads_the_password() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    for _ in 0..5 {
        let reauthenticated = users::reauthenticate(&api, &ada, "not-the-password-77").await;
        assert_eq!(reauthenticated.status, 403);
    }

    // Held against every read of a password.
    limited_while_holding(
        api.database(),
        "LOCK TABLE identities IN ACCESS EXCLUSIVE MODE",
        users::change_password(&api, &ada, users::PASSWORD, NEW_PASSWORD),
    )
    .await;
}

#[tokio::test]
async fn auth_041_a_reset_and_a_change_each_tell_the_address() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    users::register(&api, &address).await;
    ask(&api, &address).await;
    let code = code_sent(&api, &address).await;
    confirm(&api, &address, &code).await;
    api.run_jobs().await;
    let signed_in = SignedIn::from(&users::sign_in(&api, &address, NEW_PASSWORD).await);

    let changed =
        users::change_password(&api, &signed_in, NEW_PASSWORD, "quiet-harbor-73-amber").await;
    assert_eq!(changed.status, 200);
    api.run_jobs().await;

    let told: Vec<String> = mailbox::to(&address)
        .await
        .into_iter()
        .map(|email| email.subject)
        .filter(|subject| subject.contains("has changed"))
        .collect();
    assert_eq!(
        told,
        [
            "Your AntWorker password has changed",
            "Your AntWorker password has changed"
        ]
    );
}

#[tokio::test]
async fn auth_041_with_email_off_a_change_enqueues_no_email() {
    let api = Api::without_email().await;
    let ada = users::register(&api, "ada@example.com").await;

    assert_eq!(
        users::change_password(&api, &ada, users::PASSWORD, NEW_PASSWORD)
            .await
            .status,
        200
    );

    assert!(
        api.database()
            .owner_reads("SELECT kind FROM jobs")
            .await
            .is_empty()
    );
}

/// The body of a confirmation of a reset of `email`'s password with `code`, to
/// [`NEW_PASSWORD`], with `factor`'s fields, a second factor's code, added.
fn with_factor(email: &str, code: &str, factor: Value) -> Value {
    let body = json!({ "email": email, "code": code, "password": NEW_PASSWORD });
    with_fields(body, factor)
}

/// Confirms a reset of `email`'s password with `code`, to [`NEW_PASSWORD`], with `factor`'s
/// fields, a second factor's code (AUTH-098).
async fn confirm_with(api: &Api, email: &str, code: &str, factor: Value) -> Response {
    api.post(
        "/v1/password-resets/confirm",
        &with_factor(email, code, factor),
    )
    .send()
    .await
}

/// How many reset codes `user_id`'s account holds.
async fn reset_codes(api: &Api, user_id: &str) -> Vec<String> {
    api.database()
        .owner_reads(&format!(
            "SELECT count(*)::text FROM verification_codes \
             WHERE user_id = '{user_id}' AND purpose = 'password_reset'"
        ))
        .await
}

#[tokio::test]
async fn auth_098_an_account_with_an_app_resets_only_with_the_app_s_code_too() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;
    let app = second_factors::add_app(&api, &ada).await;
    // Two reset codes, so that a refusal shows that it leaves each.
    ask(&api, &address).await;
    ask(&api, &address).await;
    let code = code_sent(&api, &address).await;

    let missing = confirm(&api, &address, &code).await;
    let wrong = confirm_with(
        &api,
        &address,
        &code,
        json!({ "second_factor_code":
            second_factors::other_code(&second_factors::code(&api, &app.secret).await) }),
    )
    .await;

    // Whoever reads the mailbox alone resets nothing, and the reset codes stay (ADR-0136).
    assert_eq!(missing.status, 401);
    assert_eq!(missing.json()["code"], "auth.second_factor_missing");
    assert_eq!(wrong.status, 401);
    assert_eq!(wrong.json()["code"], "auth.invalid_second_factor");
    assert_eq!(reset_codes(&api, &ada.user_id).await, ["2"]);
    let failed: Vec<String> = log(&api, &ada.user_id)
        .await
        .into_iter()
        .filter(|entry| entry.starts_with("second_factor.check_failed"))
        .collect();
    assert_eq!(
        failed,
        [format!(
            "second_factor.check_failed - user {} {{}}",
            ada.user_id
        )]
    );
    let me = api.get("/v1/users/me").bearer(&ada.access).send().await;
    assert_eq!(me.status, 200, "the session lasts");

    let reset = confirm_with(
        &api,
        &address,
        &code,
        json!({ "second_factor_code": second_factors::code(&api, &app.secret).await }),
    )
    .await;

    assert_eq!(reset.status, 204, "{}", reset.json());
    assert_eq!(reset_codes(&api, &ada.user_id).await, ["0"]);
    let me = api.get("/v1/users/me").bearer(&ada.access).send().await;
    assert_eq!(me.status, 401);
    // The app stays, so the next sign-in asks for it (AUTH-069).
    let signed_in = users::sign_in(&api, &address, NEW_PASSWORD).await;
    assert_eq!(signed_in.status, 200);
    assert!(signed_in.json()["challenge"].is_string());
}

#[tokio::test]
async fn auth_098_a_wrong_reset_code_of_an_account_with_an_app_answers_as_without_an_app() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let grace_address = mailbox::address("grace");
    let ada = users::register(&api, &address).await;
    users::register(&api, &grace_address).await;
    second_factors::add_app(&api, &ada).await;
    // Two reset codes, so that a refusal shows that it leaves each.
    ask(&api, &address).await;
    ask(&api, &address).await;
    let code = code_sent(&api, &address).await;
    ask(&api, &grace_address).await;
    let grace_code = code_sent(&api, &grace_address).await;

    // Neither sends a second factor: the app's is checked once the reset code matched.
    let with_app = confirm(&api, &address, &mailbox::other_grouped_code(&code)).await;
    let without = confirm(
        &api,
        &grace_address,
        &mailbox::other_grouped_code(&grace_code),
    )
    .await;

    assert_eq!(with_app.status, 401);
    assert_eq!(with_app.json()["code"], "auth.invalid_reset_code");
    assert_eq!(without.status, 401);
    assert_eq!(
        without_trace(with_app.json()),
        without_trace(without.json())
    );
    assert_eq!(
        log(&api, &ada.user_id).await.last().unwrap(),
        &format!("password_reset.failed - user {} {{}}", ada.user_id)
    );
    assert_eq!(reset_codes(&api, &ada.user_id).await, ["2"]);
}

#[tokio::test]
async fn auth_098_a_recovery_code_resets_in_place_of_the_app_s_code_and_is_told() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;
    let app = second_factors::add_app(&api, &ada).await;
    ask(&api, &address).await;
    let code = code_sent(&api, &address).await;

    let reset = confirm_with(
        &api,
        &address,
        &code,
        json!({ "recovery_code": app.recovery_codes[0] }),
    )
    .await;

    assert_eq!(reset.status, 204, "{}", reset.json());
    assert_eq!(
        api.database()
            .owner_reads("SELECT count(*)::text FROM recovery_codes")
            .await,
        ["9"]
    );
    let used: Vec<String> = log(&api, &ada.user_id)
        .await
        .into_iter()
        .filter(|entry| entry.starts_with("recovery_code.used"))
        .collect();
    assert_eq!(used.len(), 1, "{used:?}");
    assert!(
        used[0].starts_with("recovery_code.used - recovery_code "),
        "{used:?}"
    );
    api.run_jobs().await;
    let told = mailbox::to(&address)
        .await
        .into_iter()
        .find(|email| email.subject.contains("A recovery code was used"))
        .expect("the email that tells the address");
    assert!(
        told.text.contains("9 recovery codes are left."),
        "{}",
        told.text
    );
}

#[tokio::test]
async fn auth_062_a_recovery_code_that_a_reset_used_works_no_more() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;
    let app = second_factors::add_app(&api, &ada).await;
    ask(&api, &address).await;
    let first = code_sent(&api, &address).await;
    let recovery = json!({ "recovery_code": app.recovery_codes[0] });
    let reset = confirm_with(&api, &address, &first, recovery.clone()).await;
    assert_eq!(reset.status, 204, "{}", reset.json());
    ask(&api, &address).await;
    let second = code_sent(&api, &address).await;

    let again = confirm_with(&api, &address, &second, recovery).await;

    assert_eq!(again.status, 401);
    assert_eq!(again.json()["code"], "auth.invalid_second_factor");
}

#[tokio::test]
async fn auth_061_a_reset_counts_its_second_factor_in_the_bucket_of_the_user_s_completions_once_its_code_matched()
 {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;
    let app = second_factors::add_app(&api, &ada).await;
    ask(&api, &address).await;
    let code = code_sent(&api, &address).await;
    let factor =
        || async { json!({ "second_factor_code": second_factors::code(&api, &app.secret).await }) };
    // The confirmation's own bucket, of the address from the client's address (AUTH-039).
    confirm(&api, &address, &mailbox::other_grouped_code(&code)).await;

    // A reset code that matches nothing counts the code in no user's bucket, so whoever knows
    // the address alone fills none.
    let wrong_code = users::buckets(&api).await;
    confirm_with(
        &api,
        &address,
        &mailbox::other_grouped_code(&code),
        factor().await,
    )
    .await;
    assert_eq!(users::buckets(&api).await, wrong_code);

    let wrong_factor = json!({ "second_factor_code":
        second_factors::other_code(&second_factors::code(&api, &app.secret).await) });
    let bucket = users::added_bucket(&api, confirm_with(&api, &address, &code, wrong_factor)).await;

    // The same bucket that the user's completions of a sign-in count in, without a device token.
    let challenge = second_factors::challenge(&api, &address).await;
    let before = users::buckets(&api).await;
    let completed = second_factors::complete(
        &api,
        &challenge,
        json!({ "code": second_factors::code(&api, &app.secret).await }),
    )
    .await;
    assert_eq!(completed.status, 201, "{}", completed.json());
    assert_eq!(users::buckets(&api).await, before);
    assert!(before.contains(&bucket));
}

#[tokio::test]
async fn auth_098_a_code_that_the_job_deleted_as_it_expired_while_the_factor_was_checked_changes_nothing()
 {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;
    let app = second_factors::add_app(&api, &ada).await;
    ask(&api, &address).await;
    let code = code_sent(&api, &address).await;
    let db = api.database();
    // The confirmation waits at the password identity, once its reset code has matched, while the
    // code's row goes, as the job of another request's code deletes a code that expired.
    let mut held = users::holding_identities(db, &ada).await;
    let sent = api.spawn(
        http::Method::POST,
        "/v1/password-resets/confirm",
        "",
        Some(with_factor(
            &address,
            &code,
            json!({ "recovery_code": app.recovery_codes[0] }),
        )),
    );
    crate::support::queries_wait_on_locks(db, 1).await;
    crate::support::execute_on(
        &mut held,
        &format!(
            "DELETE FROM verification_codes WHERE user_id = '{}' AND purpose = 'password_reset'",
            ada.user_id
        ),
    )
    .await;
    crate::support::execute_on(&mut held, "COMMIT").await;

    let (status, body) = sent.await.unwrap();

    assert_eq!(status, 401);
    assert_eq!(body["code"], "auth.invalid_reset_code");
    // The recovery code that the check accepted still works, and nothing was recorded or sent.
    assert_eq!(
        db.owner_reads("SELECT count(*)::text FROM recovery_codes")
            .await,
        ["10"]
    );
    assert!(
        log(&api, &ada.user_id)
            .await
            .iter()
            .all(|entry| !entry.starts_with("recovery_code.used")
                && !entry.starts_with("password.reset"))
    );
    let me = api.get("/v1/users/me").bearer(&ada.access).send().await;
    assert_eq!(me.status, 200, "the session lasts");
}

#[tokio::test]
async fn auth_038_a_malformed_second_factor_answers_400_at_its_field() {
    let api = Api::new().await;
    let code = "7KQM-2XWD-9RTB-H4NP";
    // Six digits that the spaces before them take past 32 characters.
    let long = format!("{}123456", " ".repeat(27));

    for (factor, field) in [
        (
            json!({ "second_factor_code": "12345" }),
            "/second_factor_code",
        ),
        (json!({ "second_factor_code": long }), "/second_factor_code"),
        (
            json!({ "second_factor_code": "123456", "recovery_code": "AAAA-AAAA-AAAA-AAAA-AAAA-AAAA" }),
            "/second_factor_code",
        ),
        (json!({ "recovery_code": "AAAA" }), "/recovery_code"),
    ] {
        let refused = api
            .post_raw(
                "/v1/password-resets/confirm",
                &with_factor("ada@example.com", code, factor),
            )
            .send()
            .await;
        assert_eq!(refused.status, 400, "{field}");
        let errors = refused.json()["errors"].clone();
        assert_eq!(errors[0]["field"], field, "{errors}");
        assert_eq!(errors[0]["code"], "invalid_code", "{errors}");
    }
}

#[tokio::test]
async fn auth_038_a_second_factor_code_of_32_characters_with_the_whitespace_around_it_resets() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;
    let app = second_factors::add_app(&api, &ada).await;
    ask(&api, &address).await;
    let code = code_sent(&api, &address).await;
    // The app's code, which the spaces before it take to 32 characters.
    let padded = format!(
        "{}{}",
        " ".repeat(26),
        second_factors::code(&api, &app.secret).await
    );

    let reset = confirm_with(
        &api,
        &address,
        &code,
        json!({ "second_factor_code": padded }),
    )
    .await;

    assert_eq!(reset.status, 204, "{}", reset.json());
    assert_eq!(reset_codes(&api, &ada.user_id).await, ["0"]);
}
