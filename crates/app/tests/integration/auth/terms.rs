//! The terms of service at a registration, which names the version in force, and what every
//! session's answer says of an acceptance that is due (the auth spec's "Terms of service",
//! AUTH-107 and AUTH-108).

use serde_json::{Value, json};

use crate::support::{
    Api, email_change, execute_on, mailbox,
    providers::{self, gives, grant, identity},
    queries_wait_on_locks,
    second_factors::{self, add_app, code},
    terms::{self, CHANGED, URL, VERSION, accept, acceptances, accepted, events},
    upstream::Upstream,
    users::{self, PASSWORD, SignedIn},
    verification, with_fields, workspaces,
};

/// Asserts that `response` is the refusal of a registration that doesn't name the terms in force.
fn refused_for_the_terms(response: &crate::support::api::Response, what: &str) {
    assert_eq!(response.status, 409, "{what}: {}", response.json());
    assert_eq!(
        response.json()["code"],
        "auth.terms_version_not_current",
        "{what}"
    );
    assert_eq!(
        response.json()["detail"],
        "A registration names, as `terms_version`, the version of the terms of service that the \
         capabilities give, or none while they give none: read them again.",
        "{what}"
    );
}

/// How many rows each table that a registration writes holds, as `<users> <sessions>
/// <identities> <audit entries> <events> <jobs>`.
async fn written(api: &Api) -> String {
    api.database()
        .owner_reads(
            "SELECT (SELECT count(*) FROM users) || ' ' || (SELECT count(*) FROM sessions) \
             || ' ' || (SELECT count(*) FROM identities) + (SELECT count(*) FROM provider_identities) \
             || ' ' || (SELECT count(*) FROM audit_entries) || ' ' || (SELECT count(*) FROM events) \
             || ' ' || (SELECT count(*) FROM jobs)",
        )
        .await
        .remove(0)
}

/// The actions of the entries that a registration records, in the order it records them.
async fn recorded(api: &Api) -> Vec<String> {
    api.database()
        .owner_reads(
            "SELECT action FROM audit_entries \
             WHERE action IN ('user.registered', 'terms.accepted') ORDER BY id",
        )
        .await
}

/// The API of a deployment that names the terms of `version`, and signs in through the stand-in
/// provider at `upstream`.
async fn with_a_provider(upstream: &Upstream, version: &str) -> Api {
    Api::with(terms::naming_version(
        providers::stand_in(upstream),
        version,
    ))
    .await
}

#[tokio::test]
async fn auth_107_a_registration_that_names_the_version_in_force_stores_its_account_s_acceptance() {
    let api = terms::naming().await;

    let registered = api
        .post("/v1/users", &terms::registration("ada@example.com"))
        .send()
        .await;

    assert_eq!(registered.status, 201, "{}", registered.json());
    assert_eq!(registered.json()["terms_acceptance_due"], false);
    let ada = SignedIn::from(&registered);
    let user = &ada.user_id;
    assert_eq!(acceptances(&api).await, vec![format!("{user} {VERSION}")]);
    // Its entry, in her own log, as she is its actor, after the registration's.
    assert_eq!(recorded(&api).await, ["user.registered", "terms.accepted"]);
    assert_eq!(
        crate::support::audit::entries(api.database(), "terms.accepted").await,
        vec![format!("{user} {user} user {user}")]
    );
    let details = crate::support::api::one(
        &api,
        "SELECT details::text FROM audit_entries WHERE action = 'terms.accepted'",
    )
    .await;
    assert_eq!(
        serde_json::from_str::<Value>(&details).unwrap(),
        json!({ "version": VERSION })
    );
    // Its event, to her own streams.
    assert_eq!(
        events(&api).await,
        vec![format!("user {user} {{\"version\": \"{VERSION}\"}}")]
    );
    // The acceptance is the one that she reads, once her account has proved its address.
    users::verified(&api, user).await;
    let read = terms::read(&api, &ada).await.json();
    assert_eq!(read["version"], VERSION);
    assert_eq!(read["url"], URL);
    assert!(read["accepted_at"].is_string(), "{read}");
}

#[tokio::test]
async fn auth_107_a_registration_that_names_another_version_or_none_answers_409_and_writes_nothing()
{
    let api = terms::naming().await;
    let before = written(&api).await;

    let none = api
        .post("/v1/users", &users::registration("ada@example.com"))
        .send()
        .await;
    let another = api
        .post(
            "/v1/users",
            &with_fields(
                users::registration("ada@example.com"),
                json!({ "terms_version": CHANGED }),
            ),
        )
        .send()
        .await;

    refused_for_the_terms(&none, "a registration that names no version");
    refused_for_the_terms(&another, "a registration that names another version");
    assert_eq!(written(&api).await, before);
    assert!(acceptances(&api).await.is_empty());
}

#[tokio::test]
async fn auth_107_while_the_deployment_names_no_terms_a_registration_names_none() {
    // With email on, the bucket of an address's registrations holds 3 (AUTH-029), and the four
    // that name a version don't count in it.
    let api = Api::new().await;
    let before = written(&api).await;

    let mut named = api
        .post("/v1/users", &terms::registration("ada@example.com"))
        .send()
        .await;
    for _ in 0..3 {
        refused_for_the_terms(&named, "a registration that names a version");
        named = api
            .post("/v1/users", &terms::registration("ada@example.com"))
            .send()
            .await;
    }
    let written_by_the_refused = written(&api).await;
    let none = api
        .post("/v1/users", &users::registration("ada@example.com"))
        .send()
        .await;
    // The address is in use from here on, which a registration that names a version isn't told.
    let named_in_use = api
        .post("/v1/users", &terms::registration("ada@example.com"))
        .send()
        .await;

    refused_for_the_terms(
        &named,
        "a registration that names a version where none is in force",
    );
    assert_eq!(written_by_the_refused, before);
    assert_eq!(none.status, 201, "{}", none.json());
    assert_eq!(none.json()["terms_acceptance_due"], false);
    refused_for_the_terms(
        &named_in_use,
        "a registration of an address in use that names a version where none is in force",
    );
    assert!(acceptances(&api).await.is_empty());
    assert_eq!(recorded(&api).await, ["user.registered"]);
}

#[tokio::test]
async fn auth_107_the_terms_refuse_a_registration_before_its_address_s_bucket_counts_it() {
    // With email on, the bucket of an address's registrations holds 3 (AUTH-029).
    let api = terms::naming().await;
    let address = mailbox::address("ada");

    // Four registrations that the terms refuse, two that name no version and two that name
    // another, where the bucket holds three.
    let another = with_fields(
        users::registration(&address),
        json!({ "terms_version": CHANGED }),
    );
    for body in [
        users::registration(&address),
        another.clone(),
        users::registration(&address),
        another,
    ] {
        let refused = api.post("/v1/users", &body).send().await;
        refused_for_the_terms(
            &refused,
            "a registration that doesn't name the version in force",
        );
    }
    let registered = api
        .post("/v1/users", &terms::registration(&address))
        .send()
        .await;
    // The address is in use from here on, which a registration that doesn't name the terms
    // isn't told.
    let in_use = api
        .post("/v1/users", &users::registration(&address))
        .send()
        .await;
    let in_use_named = api
        .post("/v1/users", &terms::registration(&address))
        .send()
        .await;

    assert_eq!(registered.status, 201, "{}", registered.json());
    refused_for_the_terms(&in_use, "a registration of an address in use");
    assert_eq!(in_use_named.status, 409);
    assert_eq!(in_use_named.json()["code"], "auth.email_in_use");
}

#[tokio::test]
async fn auth_107_a_version_that_isn_t_one_answers_400_at_its_field() {
    let upstream = Upstream::start().await;
    let api = with_a_provider(&upstream, VERSION).await;
    gives(&upstream, identity("subject-1", "ada@example.com", true));

    for version in ["", "2027 01-15", &"a".repeat(65)] {
        let version = json!({ "terms_version": version });
        // Each body breaks its route's documentation, so the tests' check of a request's body
        // is left out.
        let registration = api
            .post_raw(
                "/v1/users",
                &with_fields(users::registration("ada@example.com"), version.clone()),
            )
            .send()
            .await;
        let sign_in = api
            .post_raw(
                "/v1/sessions/provider",
                &with_fields(grant(), version.clone()),
            )
            .send()
            .await;
        for refused in [registration, sign_in] {
            assert_eq!(refused.status, 400, "{version}");
            assert_eq!(
                refused.refused_fields(),
                vec![("/terms_version".to_owned(), "invalid_version".to_owned())],
                "{version}"
            );
        }
    }
    // Beside another field that its route refuses, each is reported in the one answer (API-10).
    let version = json!({ "terms_version": "2027 01-15" });
    let registration = api
        .post_raw(
            "/v1/users",
            &with_fields(users::registration("no address"), version.clone()),
        )
        .send()
        .await;
    let sign_in = api
        .post_raw(
            "/v1/sessions/provider",
            &with_fields(
                with_fields(grant(), json!({ "code_verifier": "short" })),
                version,
            ),
        )
        .send()
        .await;
    for (refused, other) in [(registration, "/email"), (sign_in, "/code_verifier")] {
        assert_eq!(refused.status, 400, "{other}");
        let fields: Vec<String> = refused
            .refused_fields()
            .into_iter()
            .map(|(field, _)| field)
            .collect();
        assert_eq!(fields, [other, "/terms_version"]);
    }
    assert_eq!(written(&api).await, "0 0 0 0 0 0");
}

#[tokio::test]
async fn auth_107_a_sign_in_through_a_provider_that_registers_names_the_version_in_force_too() {
    let upstream = Upstream::start().await;
    let api = with_a_provider(&upstream, VERSION).await;
    // A provider that doesn't prove its address, so the registration counts in the bucket of
    // its address, which holds 3 (AUTH-029, AUTH-099).
    let address = mailbox::address("ada");
    gives(&upstream, identity("subject-1", &address, false));
    let before = written(&api).await;

    for _ in 0..2 {
        let none = providers::sign_in(&api, &grant()).await;
        let another = providers::sign_in(
            &api,
            &with_fields(grant(), json!({ "terms_version": CHANGED })),
        )
        .await;
        refused_for_the_terms(&none, "a sign-in that registers and names no version");
        refused_for_the_terms(
            &another,
            "a sign-in that registers and names another version",
        );
    }
    let written_by_the_refused = written(&api).await;
    let registered = providers::sign_in(
        &api,
        &with_fields(grant(), json!({ "terms_version": VERSION })),
    )
    .await;

    assert_eq!(written_by_the_refused, before);
    assert_eq!(registered.status, 201, "{}", registered.json());
    assert_eq!(registered.json()["terms_acceptance_due"], false);
    let user = SignedIn::from(&registered).user_id;
    assert_eq!(acceptances(&api).await, vec![format!("{user} {VERSION}")]);
    assert_eq!(recorded(&api).await, ["user.registered", "terms.accepted"]);
    assert_eq!(
        events(&api).await,
        vec![format!("user {user} {{\"version\": \"{VERSION}\"}}")]
    );
}

#[tokio::test]
async fn auth_107_while_the_deployment_names_no_terms_a_provider_s_sign_in_that_registers_names_none()
 {
    let (upstream, api) = providers::standing().await;
    gives(&upstream, identity("subject-1", "ada@example.com", true));
    let before = written(&api).await;

    let named = providers::sign_in(
        &api,
        &with_fields(grant(), json!({ "terms_version": VERSION })),
    )
    .await;
    let written_by_the_refused = written(&api).await;
    let none = providers::sign_in(&api, &grant()).await;

    refused_for_the_terms(
        &named,
        "a sign-in that registers and names a version where none is in force",
    );
    assert_eq!(written_by_the_refused, before);
    assert_eq!(none.status, 201, "{}", none.json());
    assert_eq!(none.json()["terms_acceptance_due"], false);
    assert!(acceptances(&api).await.is_empty());
    assert_eq!(recorded(&api).await, ["user.registered"]);
}

#[tokio::test]
async fn auth_107_a_sign_in_that_waited_for_the_removal_of_its_identity_names_the_terms_in_force() {
    let upstream = Upstream::start().await;
    let api = with_a_provider(&upstream, VERSION).await;
    gives(&upstream, identity("subject-1", "ada@example.com", true));
    let registered = providers::sign_in(
        &api,
        &with_fields(grant(), json!({ "terms_version": VERSION })),
    )
    .await;
    let ada = SignedIn::from(&registered);
    let db = api.database();
    // A removal of her provider identity, which holds her turn.
    let mut removal = db
        .holding(&format!(
            "SELECT 1 FROM users WHERE id = '{}' FOR NO KEY UPDATE",
            ada.user_id
        ))
        .await;

    // A sign-in that names no version, as one to an account that exists may.
    let signing_in = {
        let api = api.clone();
        tokio::spawn(async move { providers::sign_in(&api, &grant()).await })
    };
    queries_wait_on_locks(db, 1).await;
    execute_on(
        &mut removal,
        &format!(
            "DELETE FROM provider_identities WHERE user_id = '{}'",
            ada.user_id
        ),
    )
    .await;
    execute_on(&mut removal, "COMMIT").await;
    let response = signing_in.await.unwrap();

    // The subject is no account's by then, so the sign-in names the terms, or is refused, before
    // the address that her account holds is read (AUTH-076).
    refused_for_the_terms(&response, "a sign-in whose identity a removal took");
}

#[tokio::test]
async fn auth_107_the_terms_refuse_a_provider_s_sign_in_before_its_address_is_read() {
    let upstream = Upstream::start().await;
    let api = with_a_provider(&upstream, VERSION).await;
    // An account that no provider identity links holds the address that the provider gives, and
    // then the provider gives none.
    terms::register(&api, "ada@example.com").await;
    gives(&upstream, identity("subject-1", "ada@example.com", true));
    let in_use = providers::sign_in(&api, &grant()).await;
    let in_use_named = providers::sign_in(
        &api,
        &with_fields(grant(), json!({ "terms_version": VERSION })),
    )
    .await;
    gives(
        &upstream,
        json!({ "sub": "subject-2", "name": "Grace Hopper" }),
    );
    let missing = providers::sign_in(&api, &grant()).await;
    let missing_named = providers::sign_in(
        &api,
        &with_fields(grant(), json!({ "terms_version": VERSION })),
    )
    .await;

    refused_for_the_terms(&in_use, "a sign-in whose address an account holds");
    assert_eq!(in_use_named.status, 409);
    assert_eq!(in_use_named.json()["code"], "auth.email_in_use");
    refused_for_the_terms(&missing, "a sign-in whose provider gives no address");
    assert_eq!(missing_named.status, 422);
    assert_eq!(
        missing_named.json()["code"],
        "auth.provider_address_missing"
    );
}

#[tokio::test]
async fn auth_107_a_sign_in_through_a_provider_to_an_account_that_exists_accepts_nothing() {
    let upstream = Upstream::start().await;
    let api = with_a_provider(&upstream, VERSION).await;
    gives(&upstream, identity("subject-1", "ada@example.com", true));
    let registered = providers::sign_in(
        &api,
        &with_fields(grant(), json!({ "terms_version": VERSION })),
    )
    .await;
    assert_eq!(registered.status, 201, "{}", registered.json());
    let user = SignedIn::from(&registered).user_id;
    // A deploy names another version.
    let api = api
        .instance(terms::naming_version(
            providers::stand_in(&upstream),
            CHANGED,
        ))
        .await;

    // Her account signs in whatever the request names: no version, the one in force, and one
    // that isn't in force.
    let none = providers::sign_in(&api, &grant()).await;
    let in_force = providers::sign_in(
        &api,
        &with_fields(grant(), json!({ "terms_version": CHANGED })),
    )
    .await;
    let another = providers::sign_in(
        &api,
        &with_fields(grant(), json!({ "terms_version": "2099-01-01" })),
    )
    .await;

    for (signed_in, what) in [
        (&none, "no version"),
        (&in_force, "the version in force"),
        (&another, "another version"),
    ] {
        assert_eq!(signed_in.status, 201, "{what}: {}", signed_in.json());
        assert_eq!(signed_in.json()["user_id"], user.as_str(), "{what}");
        assert_eq!(signed_in.json()["terms_acceptance_due"], true, "{what}");
    }
    assert_eq!(acceptances(&api).await, vec![format!("{user} {VERSION}")]);
    assert_eq!(recorded(&api).await, ["user.registered", "terms.accepted"]);
}

#[tokio::test]
async fn auth_108_every_answer_that_holds_a_session_says_whether_an_acceptance_is_due() {
    let api = terms::naming().await;
    let registered = api
        .post("/v1/users", &terms::registration("ada@example.com"))
        .send()
        .await;
    let ada = SignedIn::from(&registered);
    users::verified(&api, &ada.user_id).await;
    let current_then = users::current(&api, &ada.access).await;
    let grace = terms::register(&api, "grace@example.com").await;
    // A deploy names another version, which her account hasn't accepted, and Grace's has: an
    // acceptance of another account's is none of hers.
    let api = terms::changed(&api).await;
    assert_eq!(accept(&api, &grace, CHANGED).await.status, 200);
    let signed_in = users::sign_in(&api, "ada@example.com", PASSWORD).await;
    let refreshed = users::refresh(&api, &ada.refresh).await;
    let ada = SignedIn::from(&signed_in);
    let current = users::current(&api, &ada.access).await;
    let reauthenticated = users::reauthenticate(&api, &ada, PASSWORD).await;
    let ada = SignedIn::from(&reauthenticated);
    assert_eq!(accept(&api, &ada, CHANGED).await.status, 200);
    let accepted_then = users::sign_in(&api, "ada@example.com", PASSWORD).await;
    let off = Api::new().await;
    let registered_off = off
        .post("/v1/users", &users::registration("ada@example.com"))
        .send()
        .await;

    for (response, due, what) in [
        (&registered, false, "a registration"),
        (&current_then, false, "the session of a registration"),
        (&signed_in, true, "a sign-in"),
        (&refreshed, true, "a refresh"),
        (&current, true, "the current session"),
        (&reauthenticated, true, "a re-authentication"),
        (
            &accepted_then,
            false,
            "a sign-in once the terms are accepted",
        ),
        (&registered_off, false, "a registration without terms"),
    ] {
        assert!(response.status.is_success(), "{what}: {}", response.json());
        assert_eq!(response.json()["terms_acceptance_due"], due, "{what}");
    }
}

#[tokio::test]
async fn auth_108_while_the_deployment_names_no_terms_no_answer_says_that_an_acceptance_is_due() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;

    let signed_in = users::sign_in(&api, "ada@example.com", PASSWORD).await;
    let refreshed = users::refresh(&api, &ada.refresh).await;
    let ada = SignedIn::from(&signed_in);
    let current = users::current(&api, &ada.access).await;
    let reauthenticated = users::reauthenticate(&api, &ada, PASSWORD).await;
    // A deploy names the terms, which her account, registered without any, hasn't accepted.
    let api = api.instance(terms::named()).await;
    let ada = SignedIn::from(&reauthenticated);
    let current_then = users::current(&api, &ada.access).await;
    let signed_in_then = users::sign_in(&api, "ada@example.com", PASSWORD).await;

    for (response, due, what) in [
        (&signed_in, false, "a sign-in"),
        (&refreshed, false, "a refresh"),
        (&current, false, "the current session"),
        (&reauthenticated, false, "a re-authentication"),
        (
            &current_then,
            true,
            "the current session once a deploy names the terms",
        ),
        (
            &signed_in_then,
            true,
            "a sign-in once a deploy names the terms",
        ),
    ] {
        assert!(response.status.is_success(), "{what}: {}", response.json());
        assert_eq!(response.json()["terms_acceptance_due"], due, "{what}");
    }
}

#[tokio::test]
async fn auth_108_the_confirmations_a_completion_and_a_change_of_the_password_say_it_too() {
    let api = terms::naming().await;
    let address = mailbox::address("ada");
    let ada = users::registered(&api, &terms::registration(&address)).await;
    let grace = terms::register(&api, "grace@example.com").await;
    let app = add_app(&api, &grace).await;
    // A deploy names another version, which neither account has accepted.
    let api = terms::changed(&api).await;
    assert_eq!(verification::ask(&api, &ada).await.status, 202);
    let sent = verification::code_sent(&api, &address).await;
    let verified = verification::confirm(&api, &ada, &sent).await;
    let new = mailbox::address("ada-new");
    assert_eq!(email_change::ask(&api, &ada, &new).await.status, 202);
    let sent = email_change::code_sent(&api, &new).await;
    let changed = email_change::confirm(&api, &ada, &new, &sent).await;
    let changed_password =
        users::change_password(&api, &ada, PASSWORD, "walnut-harbor-77-brisk").await;
    let challenge = second_factors::challenge(&api, "grace@example.com").await;
    let completed = second_factors::complete(
        &api,
        &challenge,
        json!({ "code": code(&api, &app.secret).await }),
    )
    .await;
    let grace = SignedIn::from(&completed);
    assert_eq!(accept(&api, &grace, CHANGED).await.status, 200);
    let accepted_then = users::current(&api, &grace.access).await;

    for (response, due, what) in [
        (&verified, true, "a confirmation of a code"),
        (&changed, true, "a confirmation of a change of the address"),
        (&changed_password, true, "a change of the password"),
        (&completed, true, "a completion of a sign-in"),
        (
            &accepted_then,
            false,
            "a session once the terms are accepted",
        ),
    ] {
        assert!(response.status.is_success(), "{what}: {}", response.json());
        assert_eq!(response.json()["terms_acceptance_due"], due, "{what}");
    }
}

#[tokio::test]
async fn auth_108_a_sign_in_and_a_re_authentication_through_a_provider_say_it_too() {
    let upstream = Upstream::start().await;
    let api = with_a_provider(&upstream, VERSION).await;
    gives(&upstream, identity("subject-1", "ada@example.com", true));
    let registered = providers::sign_in(
        &api,
        &with_fields(grant(), json!({ "terms_version": VERSION })),
    )
    .await;
    let signed_in = providers::sign_in(&api, &grant()).await;
    let ada = SignedIn::from(&signed_in);
    let reauthenticated = providers::reauthenticate(&api, &ada, json!({})).await;
    let ada = SignedIn::from(&reauthenticated);
    // A deploy names another version, which her account hasn't accepted.
    let api = api
        .instance(terms::naming_version(
            providers::stand_in(&upstream),
            CHANGED,
        ))
        .await;

    let reauthenticated_then = providers::reauthenticate(&api, &ada, json!({})).await;
    let signed_in_then = providers::sign_in(&api, &grant()).await;

    for (response, due, what) in [
        (&registered, false, "a registration"),
        (&signed_in, false, "a sign-in"),
        (&reauthenticated, false, "a re-authentication"),
        (
            &reauthenticated_then,
            true,
            "a re-authentication once the version changed",
        ),
        (&signed_in_then, true, "a sign-in once the version changed"),
    ] {
        assert!(response.status.is_success(), "{what}: {}", response.json());
        assert_eq!(response.json()["terms_acceptance_due"], due, "{what}");
    }
}

#[tokio::test]
async fn auth_108_an_answer_says_what_its_own_unit_of_work_reads_of_the_acceptance() {
    let api = terms::naming().await;
    let ada = terms::register(&api, "ada@example.com").await;
    // A deploy names another version, which her account hasn't accepted.
    let api = terms::changed(&api).await;
    let db = api.database();
    // Her turn, held as a change of her account holds it.
    let mut held = db
        .holding(&format!(
            "SELECT 1 FROM users WHERE id = '{}' FOR NO KEY UPDATE",
            ada.user_id
        ))
        .await;

    // A re-authentication, which her session authenticates while an acceptance is due, and
    // whose unit of work then waits for her turn.
    let reauthenticating = api.spawn(
        http::Method::POST,
        "/v1/users/me/sessions/current/reauthenticate",
        &ada.access,
        Some(json!({ "password": PASSWORD })),
    );
    queries_wait_on_locks(db, 1).await;
    // Her acceptance of the version in force commits while it waits.
    execute_on(
        &mut held,
        &format!(
            "INSERT INTO terms_acceptances (user_id, terms_version) VALUES ('{}', '{CHANGED}')",
            ada.user_id
        ),
    )
    .await;
    execute_on(&mut held, "COMMIT").await;
    let (status, body) = reauthenticating.await.unwrap();

    assert_eq!(status, 200, "{body}");
    assert_eq!(body["terms_acceptance_due"], false);
}

#[tokio::test]
async fn auth_108_an_acceptance_counts_for_the_version_it_names_alone() {
    let api = terms::naming().await;
    let ada = terms::register(&api, "ada@example.com").await;
    // A deploy names another version: her account accepted the one before it, and holds an
    // acceptance of a later one too.
    let api = terms::changed(&api).await;
    accepted(&api, &ada.user_id, "2099-01-01", 1).await;

    let session = users::current(&api, &ada.access).await;

    assert_eq!(session.status, 200);
    assert_eq!(session.json()["terms_acceptance_due"], true);
}

#[tokio::test]
async fn auth_108_an_account_from_which_an_acceptance_is_due_is_refused_nothing() {
    let api = terms::naming().await;
    let ada = terms::register(&api, "ada@example.com").await;
    let acme = workspaces::arrange(api.database(), "Acme", &[(&ada.user_id, "owner")]).await;
    // A deploy names another version, which her account hasn't accepted.
    let api = terms::changed(&api).await;

    let session = users::current(&api, &ada.access).await;
    let me = api.get("/v1/users/me").bearer(&ada.access).send().await;
    let sessions = api
        .get("/v1/users/me/sessions")
        .bearer(&ada.access)
        .send()
        .await;
    let workspace = workspaces::read(&api, &ada, &acme).await;
    let renamed = workspaces::rename(&api, &ada, &acme, "Side", &[]).await;
    let export = api
        .request(http::Method::POST, "/v1/users/me/exports")
        .bearer(&ada.access)
        .send()
        .await;
    let deleted = users::delete(&api, &ada).await;

    assert_eq!(session.json()["terms_acceptance_due"], true);
    for (response, status, what) in [
        (&session, 200, "her session"),
        (&me, 200, "her record"),
        (&sessions, 200, "her sessions"),
        (&workspace, 200, "a workspace of hers"),
        (&renamed, 200, "a rename of the workspace"),
        (&export, 202, "an export of her data"),
        (&deleted, 204, "the deletion of her account"),
    ] {
        assert_eq!(response.status, status, "{what}: {}", response.json());
    }
}
