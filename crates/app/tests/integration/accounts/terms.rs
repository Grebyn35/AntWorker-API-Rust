//! The deployment's terms of service: their settings, reading and accepting them, and what an
//! export and a deletion do with the acceptances (the accounts spec's "Terms of service",
//! ACCOUNTS-035 to ACCOUNTS-038).

use serde_json::{Value, json};

use super::exports::{built, document, download};
use crate::support::{
    Api, Options, api, audit, execute_on, query_waits_on_a_lock,
    terms::{self, CHANGED, URL, VERSION, accept, acceptances, accepted, events},
    users,
};

/// Whether `at` is a moment as the API answers one: RFC 3339, in UTC, at microseconds (API-11).
fn is_moment(at: &Value) -> bool {
    at.as_str()
        .is_some_and(|at| at.ends_with('Z') && at.len() == 27)
}

#[tokio::test]
async fn accounts_035_the_terms_are_named_by_both_settings_or_neither() {
    let version_alone = api::refusal(&Options::default().set("TERMS_VERSION", VERSION));
    let url_alone = api::refusal(&Options::default().set("TERMS_URL", URL));

    assert_eq!(version_alone, "TERMS_VERSION must be set with TERMS_URL");
    assert_eq!(url_alone, "TERMS_URL must be set with TERMS_VERSION");
}

#[tokio::test]
async fn accounts_035_startup_refuses_a_version_or_an_address_that_isn_t_one() {
    let refusal = |version: &str, url: &str| {
        api::refusal(
            &Options::default()
                .set("TERMS_VERSION", version)
                .set("TERMS_URL", url),
        )
    };

    for version in ["2027 01", "2027/01", &"a".repeat(65)] {
        assert_eq!(
            refusal(version, URL),
            "TERMS_VERSION must be 1 to 64 characters, each an ASCII letter, a digit, '.', '-' or '_'",
            "{version}"
        );
    }
    for url in [
        "http://example.com/terms",
        "https://ada@example.com/terms",
        "terms",
    ] {
        assert_eq!(
            refusal(VERSION, url),
            "TERMS_URL must be an https URL with a host, and no user or password",
            "{url}"
        );
    }
}

#[tokio::test]
async fn accounts_035_the_capabilities_give_the_terms_while_the_deployment_names_them() {
    let api = Api::with(
        Options::default()
            .set("TERMS_VERSION", VERSION)
            .set("TERMS_URL", "https://Example.COM"),
    )
    .await;
    let off = Api::new().await;

    let named = api.get("/v1/capabilities").send().await.json();
    let none = off.get("/v1/capabilities").send().await.json();

    // The address as the URL Standard serializes it.
    assert_eq!(
        named["terms_of_service"],
        json!({ "version": VERSION, "url": "https://example.com/" })
    );
    assert_eq!(none["terms_of_service"], Value::Null);
}

#[tokio::test]
async fn accounts_036_the_caller_reads_the_terms_and_their_own_acceptance_of_the_version_in_force()
{
    let api = terms::naming().await;
    let ada = terms::register(&api, "ada@example.com").await;
    let grace = terms::register(&api, "grace@example.com").await;
    // A deploy names another version, which Grace accepts, and Ada hasn't: her acceptance of the
    // version before it is none of the version in force, and Grace's is no acceptance of hers.
    let api = terms::changed(&api).await;
    assert_eq!(accept(&api, &grace, CHANGED).await.status, 200);

    let before = terms::read(&api, &ada).await;
    let accepting = accept(&api, &ada, CHANGED).await;
    let after = terms::read(&api, &ada).await;

    assert_eq!(before.status, 200);
    assert_eq!(
        before.json(),
        json!({ "version": CHANGED, "url": URL, "accepted_at": null })
    );
    assert_eq!(after.status, 200);
    assert!(is_moment(&after.json()["accepted_at"]), "{}", after.json());
    assert_eq!(after.json()["accepted_at"], accepting.json()["accepted_at"]);
    assert_eq!(after.json()["version"], CHANGED);
    assert_eq!(after.json()["url"], URL);
}

#[tokio::test]
async fn accounts_036_a_deployment_that_names_no_terms_answers_503() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;

    let read = terms::read(&api, &ada).await;

    assert_eq!(read.status, 503);
    assert_eq!(read.json()["code"], "request.feature_disabled");
}

#[tokio::test]
async fn accounts_037_accepting_stores_the_acceptance_records_it_and_tells_the_caller_s_streams() {
    let api = terms::naming().await;
    let ada = terms::register(&api, "ada@example.com").await;
    let api = terms::changed(&api).await;

    let accepted = accept(&api, &ada, CHANGED).await;

    assert_eq!(accepted.status, 200, "{}", accepted.json());
    let body = accepted.json();
    assert_eq!(body["version"], CHANGED);
    assert_eq!(body["url"], URL);
    assert!(is_moment(&body["accepted_at"]), "{body}");
    let user = &ada.user_id;
    // The acceptance of her registration, then this one.
    assert_eq!(
        acceptances(&api).await,
        vec![format!("{user} {VERSION}"), format!("{user} {CHANGED}")]
    );
    assert_eq!(
        audit::entries(api.database(), "terms.accepted").await,
        vec![format!("{user} {user} user {user}"); 2]
    );
    let details = api
        .database()
        .owner_reads(
            "SELECT details::text FROM audit_entries WHERE action = 'terms.accepted' ORDER BY id",
        )
        .await;
    assert_eq!(
        serde_json::from_str::<Value>(&details[1]).unwrap(),
        json!({ "version": CHANGED })
    );
    assert_eq!(
        events(&api).await,
        vec![
            format!("user {user} {{\"version\": \"{VERSION}\"}}"),
            format!("user {user} {{\"version\": \"{CHANGED}\"}}"),
        ]
    );
}

#[tokio::test]
async fn accounts_037_an_acceptance_is_the_caller_s_own_whatever_another_user_accepted() {
    let api = terms::naming().await;
    let ada = terms::register(&api, "ada@example.com").await;
    let grace = terms::register(&api, "grace@example.com").await;
    let api = terms::changed(&api).await;
    // Grace accepted the version in force, which is no acceptance of Ada's.
    assert_eq!(accept(&api, &grace, CHANGED).await.status, 200);
    let hers = terms::read(&api, &grace).await.json();

    let accepted = accept(&api, &ada, CHANGED).await;

    assert_eq!(accepted.status, 200, "{}", accepted.json());
    assert!(is_moment(&accepted.json()["accepted_at"]));
    let (ada_id, grace_id) = (&ada.user_id, &grace.user_id);
    assert_eq!(
        acceptances(&api).await[2..],
        [
            format!("{grace_id} {CHANGED}"),
            format!("{ada_id} {CHANGED}")
        ]
    );
    // Her acceptance records its own entry, in her own log, and publishes its own event.
    assert_eq!(
        audit::entries(api.database(), "terms.accepted").await[2..],
        [
            format!("{grace_id} {grace_id} user {grace_id}"),
            format!("{ada_id} {ada_id} user {ada_id}")
        ]
    );
    assert_eq!(
        events(&api).await[2..],
        [
            format!("user {grace_id} {{\"version\": \"{CHANGED}\"}}"),
            format!("user {ada_id} {{\"version\": \"{CHANGED}\"}}")
        ]
    );
    // Grace's stays as it was.
    assert_eq!(terms::read(&api, &grace).await.json(), hers);
}

#[tokio::test]
async fn accounts_037_accepting_a_version_again_changes_nothing_and_reads_the_first_acceptance() {
    let api = terms::naming().await;
    let ada = terms::register(&api, "ada@example.com").await;
    let registered = terms::read(&api, &ada).await;

    // The version that her registration accepted.
    let again = accept(&api, &ada, VERSION).await;

    assert_eq!(again.status, 200);
    assert_eq!(again.json(), registered.json());
    assert!(is_moment(&again.json()["accepted_at"]), "{}", again.json());
    assert_eq!(acceptances(&api).await.len(), 1);
    assert_eq!(
        audit::entries(api.database(), "terms.accepted").await.len(),
        1
    );
    assert_eq!(events(&api).await.len(), 1);
}

#[tokio::test]
async fn accounts_037_a_version_that_isn_t_the_one_in_force_answers_409_and_changes_nothing() {
    let api = terms::naming().await;
    let ada = terms::register(&api, "ada@example.com").await;
    let api = terms::changed(&api).await;

    // The version before the one in force, which she accepted, and one that was never in force.
    let earlier = accept(&api, &ada, VERSION).await;
    let never = accept(&api, &ada, "2099-01-01").await;

    for refused in [&earlier, &never] {
        assert_eq!(refused.status, 409);
        assert_eq!(refused.json()["code"], "accounts.terms_version_not_current");
    }
    assert_eq!(
        acceptances(&api).await,
        vec![format!("{} {VERSION}", ada.user_id)]
    );
    assert_eq!(
        audit::entries(api.database(), "terms.accepted").await.len(),
        1
    );
    assert_eq!(events(&api).await.len(), 1);
}

#[tokio::test]
async fn accounts_037_a_body_that_names_no_version_answers_400() {
    let api = terms::naming().await;
    let ada = terms::register(&api, "ada@example.com").await;
    let api = terms::changed(&api).await;
    // Each body breaks the route's documentation, so the tests' check of a request's body is
    // left out.
    let send = |body: Value| {
        api.post_raw("/v1/users/me/terms/accept", &body)
            .bearer(&ada.access)
            .send()
    };

    for version in ["", "2027 06-01", &"a".repeat(65)] {
        let refused = send(json!({ "version": version })).await;
        assert_eq!(refused.status, 400, "{version}");
        assert_eq!(
            refused.refused_fields(),
            vec![("/version".to_owned(), "invalid_version".to_owned())],
            "{version}"
        );
    }
    for body in [
        json!({}),
        json!({ "version": 2027 }),
        json!({ "version": CHANGED, "accepted": true }),
    ] {
        let refused = send(body.clone()).await;
        assert_eq!(refused.status, 400, "{body}");
        assert_eq!(refused.json()["code"], "request.invalid_body", "{body}");
    }
    assert_eq!(acceptances(&api).await.len(), 1);
}

#[tokio::test]
async fn accounts_037_a_deployment_that_names_no_terms_answers_503_once_the_body_converts() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;

    let converts = accept(&api, &ada, VERSION).await;
    // A body that breaks the route's documentation, which the tests' check of a request's body
    // leaves to the route.
    let doesn_t = api
        .post_raw(
            "/v1/users/me/terms/accept",
            &json!({ "version": "2027 01-15" }),
        )
        .bearer(&ada.access)
        .send()
        .await;

    assert_eq!(converts.status, 503);
    assert_eq!(converts.json()["code"], "request.feature_disabled");
    assert_eq!(doesn_t.status, 400);
    assert!(acceptances(&api).await.is_empty());
}

#[tokio::test]
async fn accounts_037_of_two_acceptances_of_one_version_the_second_waits_for_the_first_and_records_nothing()
 {
    let api = terms::naming().await;
    let ada = terms::register(&api, "ada@example.com").await;
    let api = terms::changed(&api).await;
    let db = api.database();
    // The first, whose insert hasn't committed.
    let mut first = db
        .holding(&format!(
            "INSERT INTO terms_acceptances (user_id, terms_version) VALUES ('{}', '{CHANGED}')",
            ada.user_id
        ))
        .await;

    let second = api.spawn(
        http::Method::POST,
        "/v1/users/me/terms/accept",
        &ada.access,
        Some(json!({ "version": CHANGED })),
    );
    query_waits_on_a_lock(db, "INSERT INTO terms_acceptances").await;
    execute_on(&mut first, "COMMIT").await;
    let (status, body) = second.await.unwrap();

    assert_eq!(status, 200, "{body}");
    assert!(is_moment(&body["accepted_at"]), "{body}");
    assert_eq!(acceptances(&api).await.len(), 2);
    // Her registration's entry and event alone.
    assert_eq!(
        audit::entries(api.database(), "terms.accepted").await.len(),
        1
    );
    assert_eq!(events(&api).await.len(), 1);
}

#[tokio::test]
async fn accounts_038_the_export_holds_the_user_s_acceptances_and_the_deletion_deletes_them() {
    let api = terms::naming().await;
    let ada = terms::register(&api, "ada@example.com").await;
    let grace = terms::register(&api, "grace@example.com").await;
    // An older acceptance, of a version whose label sorts after the other as text.
    accepted(&api, &ada.user_id, "2099-01-01", 30).await;

    let id = built(&api, &ada).await;
    let archive = download(&api, &ada, &id, &[]).await.body;
    let deleted = users::delete(&api, &ada).await;

    let exported = document(&archive, "accounts/terms_acceptances.json");
    let versions: Vec<&Value> = exported
        .iter()
        .map(|record| &record["terms_version"])
        .collect();
    assert_eq!(
        versions,
        [&json!("2099-01-01"), &json!(VERSION)],
        "the oldest first"
    );
    for record in &exported {
        let mut fields: Vec<&String> = record.as_object().unwrap().keys().collect();
        fields.sort();
        assert_eq!(fields, ["created_at", "terms_version"]);
        assert!(is_moment(&record["created_at"]), "{record}");
    }
    assert_eq!(deleted.status, 204, "{}", deleted.json());
    assert_eq!(
        acceptances(&api).await,
        vec![format!("{} {VERSION}", grace.user_id)]
    );
}

#[tokio::test]
async fn accounts_038_the_export_of_a_user_who_accepted_nothing_holds_the_document_without_a_record()
 {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;

    let id = built(&api, &ada).await;
    let archive = download(&api, &ada, &id, &[]).await.body;

    assert!(document(&archive, "accounts/terms_acceptances.json").is_empty());
}

#[tokio::test]
async fn accounts_019_an_acceptance_of_the_terms_that_waited_for_the_account_s_deletion_answers_401()
 {
    let api = terms::naming().await;
    let ada = terms::register(&api, "ada@example.com").await;
    let api = terms::changed(&api).await;
    let db = api.database();
    // A deletion that holds the user's row as its last step does, `FOR UPDATE`.
    let mut deletion = db
        .holding(&format!("DELETE FROM users WHERE id = '{}'", ada.user_id))
        .await;

    let acceptance = api.spawn(
        http::Method::POST,
        "/v1/users/me/terms/accept",
        &ada.access,
        Some(json!({ "version": CHANGED })),
    );
    query_waits_on_a_lock(db, "INSERT INTO terms_acceptances").await;
    execute_on(&mut deletion, "COMMIT").await;
    let (status, body) = acceptance.await.unwrap();

    assert_eq!(status, 401, "{body}");
    assert_eq!(body["code"], "request.unauthenticated");
    assert!(acceptances(&api).await.is_empty());
}

#[tokio::test]
async fn accounts_038_a_deletion_waits_for_an_acceptance_and_deletes_it_with_the_account() {
    let api = terms::naming().await;
    let ada = terms::register(&api, "ada@example.com").await;
    let db = api.database();
    // An acceptance whose insert holds the user's row `FOR KEY SHARE`, and hasn't committed.
    let mut acceptance = db
        .holding(&format!(
            "INSERT INTO terms_acceptances (user_id, terms_version) VALUES ('{}', '{CHANGED}')",
            ada.user_id
        ))
        .await;

    let deletion = users::deleting(&api, &ada);
    query_waits_on_a_lock(db, "FROM users WHERE id = $1 FOR UPDATE").await;
    execute_on(&mut acceptance, "COMMIT").await;
    let deleted = deletion.await.unwrap();

    assert_eq!(deleted.status, 204, "{}", deleted.json());
    assert!(acceptances(&api).await.is_empty());
}
