//! The refusal of an account that hasn't accepted the deployment's terms of service, but where
//! accepting them and leaving need, and what every session's answer says of it (the auth spec's
//! "Terms of service", AUTH-106).

use serde_json::json;

use crate::accounts::exports::download;
use crate::support::{
    Api, email_change, mailbox,
    providers::{self, gives, grant, identity},
    second_factors::{self, add_app, code},
    terms::{self, URL, VERSION, accept, accepted},
    upstream::Upstream,
    users::{self, PASSWORD, SignedIn},
    verification, workspaces,
};

/// Asserts that `response` is the refusal of an account that must still accept the terms.
fn refused_for_the_terms(response: &crate::support::api::Response, what: &str) {
    assert_eq!(response.status, 403, "{what}: {}", response.json());
    assert_eq!(
        response.json()["code"],
        "request.terms_acceptance_required",
        "{what}"
    );
    assert_eq!(
        response.json()["detail"],
        "Accept the terms of service in force first.",
        "{what}"
    );
}

#[tokio::test]
async fn auth_106_an_account_that_hasn_t_accepted_the_terms_is_refused_but_where_accepting_them_needs()
 {
    let api = terms::naming().await;
    let ada = users::register(&api, "ada@example.com").await;
    let acme = workspaces::arrange(api.database(), "Acme", &[(&ada.user_id, "owner")]).await;

    for path in [
        "/v1/users/me".to_owned(),
        "/v1/users/me/sessions".to_owned(),
        format!("/v1/workspaces/{acme}"),
    ] {
        refused_for_the_terms(&api.get(&path).bearer(&ada.access).send().await, &path);
    }
    let renamed = workspaces::rename(&api, &ada, &acme, "Side", &[]).await;
    refused_for_the_terms(&renamed, "a rename of the workspace");

    // A route that verifying an address needs passes, and so do those that accepting needs.
    let session = users::current(&api, &ada.access).await;
    assert_eq!(session.status, 200);
    assert_eq!(session.json()["terms_acceptance_required"], true);
    assert_eq!(terms::read(&api, &ada).await.status, 200);
    assert_eq!(accept(&api, &ada, VERSION).await.status, 200);

    // The acceptance counts from the next request on.
    let me = api.get("/v1/users/me").bearer(&ada.access).send().await;
    assert_eq!(me.status, 200);
    assert_eq!(workspaces::read(&api, &ada, &acme).await.status, 200);
    assert_eq!(
        users::current(&api, &ada.access).await.json()["terms_acceptance_required"],
        false
    );
}

#[tokio::test]
async fn auth_106_an_account_that_hasn_t_accepted_the_terms_leaves_with_its_data() {
    let api = terms::naming().await;
    let ada = users::register(&api, "ada@example.com").await;

    // Re-authenticating is among the routes that verifying an address needs.
    let reauthenticated = users::reauthenticate(&api, &ada, PASSWORD).await;
    assert_eq!(reauthenticated.status, 200);
    let ada = SignedIn::from(&reauthenticated);
    let requested = api
        .request(http::Method::POST, "/v1/users/me/exports")
        .bearer(&ada.access)
        .send()
        .await;
    assert_eq!(requested.status, 202, "{}", requested.json());
    let id = requested.json()["id"].as_str().unwrap().to_owned();
    api.run_jobs().await;
    let listed = api
        .get("/v1/users/me/exports")
        .bearer(&ada.access)
        .send()
        .await;
    assert_eq!(listed.status, 200);
    let read = api
        .get(&format!("/v1/users/me/exports/{id}"))
        .bearer(&ada.access)
        .send()
        .await;
    assert_eq!(read.status, 200);
    assert_eq!(read.json()["state"], "ready");
    assert_eq!(download(&api, &ada, &id, &[]).await.status, 200);
    let deleted = users::delete(&api, &ada).await;

    assert_eq!(deleted.status, 204, "{}", deleted.json());
    assert!(
        crate::support::api::reads(&api, "SELECT id::text FROM users")
            .await
            .is_empty()
    );
}

#[tokio::test]
async fn auth_106_an_acceptance_counts_for_the_version_it_names_alone() {
    let api = terms::naming().await;
    let ada = users::register(&api, "ada@example.com").await;
    // Ada accepted the version before the one in force, and a later one.
    accepted(&api, &ada.user_id, "2026-01-01", 30).await;
    accepted(&api, &ada.user_id, "2099-01-01", 1).await;

    let me = api.get("/v1/users/me").bearer(&ada.access).send().await;

    refused_for_the_terms(&me, "an account that accepted other versions");
}

#[tokio::test]
async fn auth_106_an_account_that_must_prove_its_address_is_refused_for_that_first() {
    let api = terms::naming().await;
    let ada = users::register_unverified(&api, &mailbox::address("ada")).await;

    // A route that both checks refuse, and one that the terms check passes.
    let me = api.get("/v1/users/me").bearer(&ada.access).send().await;
    let read = terms::read(&api, &ada).await;
    let session = users::current(&api, &ada.access).await;

    assert_eq!(me.status, 403);
    assert_eq!(me.json()["code"], "request.email_unverified");
    assert_eq!(read.status, 403);
    assert_eq!(read.json()["code"], "request.email_unverified");
    assert_eq!(session.status, 200);
    assert_eq!(session.json()["email_verification_required"], true);
    assert_eq!(session.json()["terms_acceptance_required"], true);
}

#[tokio::test]
async fn auth_106_an_account_that_must_also_set_up_an_app_sets_it_up_and_leaves_without_accepting()
{
    let api = Api::with(terms::named().set("SECOND_FACTOR_REQUIRED", true)).await;
    let ada = users::register(&api, "ada@example.com").await;
    let export = || {
        api.request(http::Method::POST, "/v1/users/me/exports")
            .bearer(&ada.access)
            .send()
    };

    // A route that leaving needs waits for the app, a route that setting it up needs serves the
    // account, and so does one that reading the terms needs.
    let without_app = export().await;
    let factors = second_factors::read(&api, &ada).await;
    let read = terms::read(&api, &ada).await;
    add_app(&api, &ada).await;
    let with_app = export().await;
    let me = api.get("/v1/users/me").bearer(&ada.access).send().await;

    assert_eq!(without_app.status, 403);
    assert_eq!(
        without_app.json()["code"],
        "request.second_factor_setup_required"
    );
    assert_eq!(factors.status, 200);
    assert_eq!(read.status, 200);
    assert_eq!(with_app.status, 202, "{}", with_app.json());
    refused_for_the_terms(&me, "an account with its app that owes the terms");
    let session = users::current(&api, &ada.access).await.json();
    assert_eq!(session["terms_acceptance_required"], true);
    assert_eq!(session["second_factor_setup_required"], false);
}

#[tokio::test]
async fn auth_106_an_owner_that_hasn_t_accepted_the_terms_hands_its_workspace_over_or_deletes_it_and_leaves()
 {
    let api = terms::naming().await;
    let bob = users::register(&api, "bob@example.com").await;
    let grace = users::register(&api, "grace@example.com").await;
    let ian = users::register(&api, "ian@example.com").await;
    let acme = workspaces::arrange(
        api.database(),
        "Acme",
        &[(&bob.user_id, "owner"), (&grace.user_id, "admin")],
    )
    .await;
    let side = workspaces::arrange(
        api.database(),
        "Side",
        &[(&bob.user_id, "owner"), (&ian.user_id, "member")],
    )
    .await;

    // The account owns workspaces that have other members, so its deletion waits for them.
    let refused = users::delete(&api, &bob).await;
    let transferred = workspaces::transfer(&api, &bob, &acme, &grace.user_id).await;
    let deleted_side = api
        .request(http::Method::DELETE, &format!("/v1/workspaces/{side}"))
        .bearer(&bob.access)
        .send()
        .await;
    let deleted = users::delete(&api, &bob).await;

    assert_eq!(refused.status, 409, "{}", refused.json());
    assert_eq!(refused.json()["code"], "auth.owns_shared_workspace");
    assert_eq!(transferred.status, 204, "{}", transferred.json());
    assert_eq!(deleted_side.status, 204, "{}", deleted_side.json());
    assert_eq!(deleted.status, 204, "{}", deleted.json());
}

/// The routes that an account that must still accept the terms is served, each as its method and
/// its path, with `{id}` for each parameter (AUTH-106): those that verifying an address needs
/// (AUTH-025), accepting the terms, setting an app up (AUTH-070), and leaving.
const SERVED: [(&str, &str); 20] = [
    ("POST", "/v1/users/me/email/verification"),
    ("POST", "/v1/users/me/email/verification/confirm"),
    ("GET", "/v1/users/me/sessions/current"),
    ("DELETE", "/v1/users/me/sessions/current"),
    ("POST", "/v1/users/me/sessions/current/reauthenticate"),
    (
        "POST",
        "/v1/users/me/sessions/current/reauthenticate/provider",
    ),
    ("POST", "/v1/users/me/email/change"),
    ("POST", "/v1/users/me/email/change/confirm"),
    ("GET", "/v1/users/me/terms"),
    ("POST", "/v1/users/me/terms/accept"),
    ("GET", "/v1/users/me/second-factors"),
    ("POST", "/v1/users/me/second-factors/totp/setup"),
    ("POST", "/v1/users/me/second-factors/totp/setup/confirm"),
    ("DELETE", "/v1/users/me"),
    ("POST", "/v1/users/me/exports"),
    ("GET", "/v1/users/me/exports"),
    ("GET", "/v1/users/me/exports/{id}"),
    ("GET", "/v1/users/me/exports/{id}/content"),
    ("POST", "/v1/workspaces/{id}/transfer"),
    ("DELETE", "/v1/workspaces/{id}"),
];

#[tokio::test]
async fn auth_106_every_route_that_isn_t_public_refuses_an_account_that_owes_the_terms_but_those_it_lists()
 {
    let api = terms::naming().await;
    let ada = users::register(&api, "ada@example.com").await;
    let mut operations = api.operations();
    // Deleting the account and signing out end the session that the other requests carry, so
    // they go last, in that order.
    operations.sort_by_key(|(method, path, _)| {
        let ends = |end: &str| *method == http::Method::DELETE && path == end;
        u8::from(ends("/v1/users/me")) + 2 * u8::from(ends("/v1/users/me/sessions/current"))
    });
    let (mut refused, mut others) = (0, Vec::new());

    for (method, path, access) in operations {
        if access == "public" {
            continue;
        }
        let response = api
            .request(method.clone(), &path)
            .header("content-type", "application/json")
            .body("{}")
            .bearer(&ada.access)
            .send()
            .await;
        if response.status == 403 && response.json()["code"] == "request.terms_acceptance_required"
        {
            refused += 1;
        } else {
            // The ID that `operations` gives each parameter.
            let path = path.replace("01900000-0000-7000-8000-000000000000", "{id}");
            others.push((method.to_string(), path));
        }
    }

    others.sort();
    let mut served = SERVED.map(|(method, path)| (method.to_owned(), path.to_owned()));
    served.sort();
    assert_eq!(others, served);
    assert!(refused >= 7, "only {refused} routes refused");
}

#[tokio::test]
async fn auth_106_every_answer_that_holds_a_session_says_whether_its_account_must_accept_the_terms()
{
    let api = terms::naming().await;
    let registered = api
        .post("/v1/users", &users::registration("ada@example.com"))
        .send()
        .await;
    let ada = SignedIn::from(&registered);
    users::verified(&api, &ada.user_id).await;
    let signed_in = users::sign_in(&api, "ada@example.com", PASSWORD).await;
    let refreshed = users::refresh(&api, &ada.refresh).await;
    let ada = SignedIn::from(&signed_in);
    let current = users::current(&api, &ada.access).await;
    let reauthenticated = users::reauthenticate(&api, &ada, PASSWORD).await;
    let ada = SignedIn::from(&reauthenticated);
    assert_eq!(accept(&api, &ada, VERSION).await.status, 200);
    let accepted_then = users::sign_in(&api, "ada@example.com", PASSWORD).await;
    let off = Api::new().await;
    let registered_off = off
        .post("/v1/users", &users::registration("ada@example.com"))
        .send()
        .await;

    for (response, required, what) in [
        (&registered, true, "a registration"),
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
        assert_eq!(
            response.json()["terms_acceptance_required"],
            required,
            "{what}"
        );
    }
}

#[tokio::test]
async fn auth_106_a_registration_and_a_sign_in_through_a_provider_say_it_too() {
    let upstream = Upstream::start().await;
    let api = Api::with(
        providers::stand_in(&upstream)
            .set("TERMS_VERSION", VERSION)
            .set("TERMS_URL", URL),
    )
    .await;
    gives(&upstream, identity("subject-1", "ada@example.com", true));

    let registered = providers::sign_in(&api, &grant()).await;
    let signed_in = providers::sign_in(&api, &grant()).await;
    let ada = SignedIn::from(&signed_in);
    let me = api.get("/v1/users/me").bearer(&ada.access).send().await;

    for (response, what) in [(&registered, "a registration"), (&signed_in, "a sign-in")] {
        assert!(response.status.is_success(), "{what}: {}", response.json());
        assert_eq!(response.json()["terms_acceptance_required"], true, "{what}");
    }
    refused_for_the_terms(&me, "an account that a provider registered");
    // Nothing of a provider's account accepts for its user.
    assert_eq!(
        json!(terms::read(&api, &ada).await.json()["accepted_at"]),
        json!(null)
    );
}

#[tokio::test]
async fn auth_106_the_confirmations_a_completion_and_a_change_of_the_password_say_it_too() {
    let api = terms::naming().await;
    let address = mailbox::address("ada");
    let ada = users::register_unverified(&api, &address).await;
    assert_eq!(verification::ask(&api, &ada).await.status, 202);
    let sent = verification::code_sent(&api, &address).await;
    let verified = verification::confirm(&api, &ada, &sent).await;
    let new = mailbox::address("ada-new");
    assert_eq!(email_change::ask(&api, &ada, &new).await.status, 202);
    let sent = email_change::code_sent(&api, &new).await;
    let changed = email_change::confirm(&api, &ada, &new, &sent).await;
    // A change of the password is no route that accepting the terms or leaving needs, so it
    // waits for the acceptance, and its answer then says that none is due.
    let password = "walnut-harbor-77-brisk";
    let refused = users::change_password(&api, &ada, PASSWORD, password).await;
    assert_eq!(accept(&api, &ada, VERSION).await.status, 200);
    let changed_password = users::change_password(&api, &ada, PASSWORD, password).await;
    // Grace's app, which setting up waits for the terms, then a deploy that names another
    // version, which her acceptance of this one doesn't count for.
    let grace = users::register(&api, "grace@example.com").await;
    assert_eq!(accept(&api, &grace, VERSION).await.status, 200);
    let app = add_app(&api, &grace).await;
    api.database()
        .owner_executes("DELETE FROM terms_acceptances")
        .await;
    let challenge = second_factors::challenge(&api, "grace@example.com").await;
    let completed = second_factors::complete(
        &api,
        &challenge,
        json!({ "code": code(&api, &app.secret).await }),
    )
    .await;

    for (response, required, what) in [
        (&verified, true, "a confirmation of a code"),
        (&changed, true, "a confirmation of a change of the address"),
        (&completed, true, "a completion of a sign-in"),
        (&changed_password, false, "a change of the password"),
    ] {
        assert!(response.status.is_success(), "{what}: {}", response.json());
        assert_eq!(
            response.json()["terms_acceptance_required"],
            required,
            "{what}"
        );
    }
    refused_for_the_terms(&refused, "a change of the password before the acceptance");
}

#[tokio::test]
async fn auth_106_a_re_authentication_through_a_provider_says_it_too() {
    let upstream = Upstream::start().await;
    let api = Api::with(
        providers::stand_in(&upstream)
            .set("TERMS_VERSION", VERSION)
            .set("TERMS_URL", URL),
    )
    .await;
    gives(&upstream, identity("subject-1", "ada@example.com", true));
    let ada = SignedIn::from(&providers::sign_in(&api, &grant()).await);

    let reauthenticated = providers::reauthenticate(&api, &ada, json!({})).await;

    assert_eq!(reauthenticated.status, 200, "{}", reauthenticated.json());
    assert_eq!(reauthenticated.json()["terms_acceptance_required"], true);
}
