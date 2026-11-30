//! The operator's setup of a workspace, which the binary's subcommand `setup-workspace` runs
//! (the workspaces spec's "The setup subcommand", WORKSPACES-023 to WORKSPACES-028), and the terms
//! of service that the reset of its owner's first password accepts (AUTH-109).

use serde_json::{Value, json};

use crate::{
    accounts::exports::{built, document, download},
    support::{
        Api,
        api::{Response, one, reads},
        audit, execute_on, mailbox,
        operator::{self, EMAIL_OFF, SENDS_EMAIL, finished, refused},
        password_reset, query_waits_on_a_lock, streams, terms,
        users::{self, PASSWORD},
        workspaces,
    },
};

/// The subcommand, which a line of its log names as its area (OPS-03).
const AREA: &str = "setup-workspace";

/// The subject of the email that tells an address the workspace Acme was set up for it.
const TOLD: &str = "The workspace Acme was set up for you on AntWorker";

/// Each workspace's ID and name, the oldest first.
async fn workspaces(api: &Api) -> Vec<(String, String)> {
    reads(
        api,
        "SELECT id::text || ' ' || name FROM workspaces ORDER BY id",
    )
    .await
    .iter()
    .map(|row| {
        let (id, name) = row.split_once(' ').unwrap();
        (id.to_owned(), name.to_owned())
    })
    .collect()
}

/// Each membership: its workspace, its user and its role, by workspace.
async fn memberships(api: &Api) -> Vec<String> {
    reads(
        api,
        "SELECT workspace_id || ' ' || user_id || ' ' || role FROM workspace_memberships \
         ORDER BY workspace_id",
    )
    .await
}

/// The log, actor, target, resource and details of each entry of `action`, the oldest first,
/// with `-` for no actor, no target or no resource ID, and how many of them record a client, an
/// address or a user agent. This part's file keeps its own copy (TEST-09).
async fn entries(api: &Api, action: &str) -> (Vec<String>, usize) {
    let entries = reads(
        api,
        &format!(
            "SELECT scope || ' ' || coalesce(workspace_id, user_id) || ' ' \
             || coalesce(actor_user_id::text, '-') || ' ' || coalesce(target_user_id::text, '-') \
             || ' ' || resource_type || ' ' || coalesce(resource_id::text, '-') || ' ' \
             || details::text \
             FROM audit_entries WHERE action = '{action}' ORDER BY id"
        ),
    )
    .await;
    (entries, audit::with_a_client(api.database(), action).await)
}

/// The user of each email job that tells an address a workspace was set up, `-` for no one.
async fn email_jobs(api: &Api) -> Vec<String> {
    reads(
        api,
        "SELECT coalesce(user_id::text, '-') FROM jobs WHERE kind = 'platform.send_email' \
         AND payload::text LIKE '%was set up for you%' ORDER BY id",
    )
    .await
}

/// The newest email that tells `address` the workspace Acme was set up for it, once the API's
/// jobs have run.
async fn told(api: &Api, address: &str) -> mailbox::Email {
    api.run_jobs().await;
    mailbox::to(address)
        .await
        .into_iter()
        .find(|email| email.subject == TOLD)
        .expect("the email that tells the address")
}

/// How many rows `table` holds.
async fn count(api: &Api, table: &str) -> String {
    reads(api, &format!("SELECT count(*)::text FROM {table}"))
        .await
        .remove(0)
}

#[tokio::test]
async fn workspaces_023_a_run_creates_the_workspace_for_the_account_that_holds_the_address() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;
    // The registration's session published its start (AUTH-046).
    api.database().owner_executes("DELETE FROM events").await;
    let mut signals = api.database().signals().await;

    let run = operator::run(
        &api,
        AREA,
        &SENDS_EMAIL,
        &["  Acme \t Labs ", &address.to_uppercase()],
    )
    .await;
    let listed = api.get("/v1/workspaces").bearer(&ada.access).send().await;

    let created = workspaces(&api).await;
    assert_eq!(created.len(), 1, "{created:?}");
    let (id, name) = &created[0];
    assert_eq!(name, "Acme Labs");
    finished(
        &run,
        AREA,
        &format!(
            "set up the workspace {id}, whose owner is the account that holds the address, which \
             is told"
        ),
        &["Acme", &address, &address.to_uppercase()],
    );
    let user = &ada.user_id;
    assert_eq!(memberships(&api).await, [format!("{id} {user} owner")]);
    let (recorded, with_client) = entries(&api, "workspace.created").await;
    assert_eq!(
        recorded,
        [format!("workspace {id} - {user} workspace {id} {{}}")]
    );
    assert_eq!(
        reads(
            &api,
            "SELECT coalesce(permission, '-') FROM audit_entries WHERE action = 'workspace.created'"
        )
        .await,
        ["workspace.read"]
    );
    assert_eq!(with_client, 0, "an operator's subcommand records no client");
    // No session of the owner's created the workspace, so no event tells them: the signal
    // closes their streams.
    assert_eq!(count(&api, "events").await, "0");
    let signalled = signals.received().await;
    assert_eq!(signalled.len(), 1, "{signalled:?}");
    assert_eq!(signalled[0]["kind"], "membership_changed");
    assert_eq!(signalled[0]["user_id"], user.as_str());
    assert_eq!(signalled[0]["workspace_id"], id.as_str());
    // The owner reads the workspace as its owner.
    assert_eq!(listed.json()["items"][0]["id"], id.as_str());
    assert_eq!(listed.json()["items"][0]["role"], "owner");
}

#[tokio::test]
async fn workspaces_023_the_owner_s_open_stream_closes_so_its_client_reads_the_workspaces_again() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;
    let mut stream = streams::connect(&api, &ada.access, None).await;
    stream.opened().await;

    let run = operator::run(&api, AREA, &SENDS_EMAIL, &["Acme", &address]).await;
    let (before, reason) = stream.closed().await;

    assert_eq!(run.status.code(), Some(0));
    assert!(before.is_empty(), "{before:?}");
    assert_eq!(reason, "access_changed");
}

#[tokio::test]
async fn workspaces_024_with_email_on_an_account_that_proved_its_address_becomes_the_owner() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;

    let run = operator::run(&api, AREA, &SENDS_EMAIL, &["Acme", &address]).await;

    assert_eq!(run.status.code(), Some(0));
    let id = workspaces(&api).await.remove(0).0;
    assert_eq!(
        memberships(&api).await,
        [format!("{id} {} owner", ada.user_id)]
    );
    assert_eq!(count(&api, "users").await, "1");
    assert!(entries(&api, "user.created").await.0.is_empty());
}

#[tokio::test]
async fn workspaces_024_with_email_on_a_run_creates_the_account_when_none_holds_the_address() {
    let api = Api::new().await;
    let address = mailbox::address("ada");

    let run = operator::run(
        &api,
        AREA,
        &SENDS_EMAIL,
        &["Acme", &address, "  Ada \t Lovelace "],
    )
    .await;

    let id = workspaces(&api).await.remove(0).0;
    finished(
        &run,
        AREA,
        &format!(
            "set up the workspace {id}, and created its owner's account, which has no password; \
             its address is told how to set one"
        ),
        &["Acme", &address, "Lovelace"],
    );
    let accounts = reads(
        &api,
        "SELECT id::text || ' ' || email || ' ' || email_verified || ' ' || name FROM users",
    )
    .await;
    assert_eq!(accounts.len(), 1, "{accounts:?}");
    let user = accounts[0].split(' ').next().unwrap();
    assert_eq!(accounts, [format!("{user} {address} false Ada Lovelace")]);
    assert_eq!(count(&api, "identities").await, "0");
    assert_eq!(count(&api, "provider_identities").await, "0");
    assert_eq!(memberships(&api).await, [format!("{id} {user} owner")]);
    let (recorded, with_client) = entries(&api, "user.created").await;
    assert_eq!(recorded, [format!("user {user} - - user {user} {{}}")]);
    assert_eq!(with_client, 0, "an operator's subcommand records no client");
}

#[tokio::test]
async fn workspaces_024_the_new_account_s_owner_sets_a_password_through_a_reset_and_signs_in() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let run = operator::run(
        &api,
        AREA,
        &SENDS_EMAIL,
        &["Acme", &address, "Ada Lovelace"],
    )
    .await;
    assert_eq!(run.status.code(), Some(0));
    let id = workspaces(&api).await.remove(0).0;

    let asked = password_reset::ask(&api, &address).await;
    let code = password_reset::code_sent(&api, &address).await;
    let confirmed = api
        .post(
            "/v1/password-resets/confirm",
            &json!({ "email": address, "code": code, "password": PASSWORD }),
        )
        .send()
        .await;
    let signed_in = users::sign_in(&api, &address, PASSWORD).await;

    assert_eq!(asked.status, 202);
    assert_eq!(confirmed.status, 204, "{}", confirmed.json());
    assert_eq!(signed_in.status, 201, "{}", signed_in.json());
    // The reset proved the address, so the API serves the account.
    assert_eq!(signed_in.json()["email_verification_required"], false);
    // The deployment names no terms of service, so no acceptance is due.
    assert_eq!(signed_in.json()["terms_acceptance_due"], false);
    let access = signed_in.json()["access_token"]
        .as_str()
        .unwrap()
        .to_owned();
    let read = api
        .get(&format!("/v1/workspaces/{id}"))
        .bearer(&access)
        .send()
        .await;
    assert_eq!(read.status, 200);
    assert_eq!(read.json()["role"], "owner");
}

#[tokio::test]
async fn workspaces_024_the_new_account_has_accepted_no_terms_of_service() {
    let api = terms::naming().await;
    let address = mailbox::address("ada");

    let run = operator::run(
        &api,
        AREA,
        &SENDS_EMAIL,
        &["Acme", &address, "Ada Lovelace"],
    )
    .await;

    assert_eq!(run.status.code(), Some(0));
    assert_eq!(count(&api, "users").await, "1");
    let user = one(&api, "SELECT id::text FROM users").await;
    let after_the_run = terms::acceptances(&api).await;
    let recorded = entries(&api, "terms.accepted").await.0;
    // Its owner accepts the terms as they set its first password (AUTH-109).
    assert_eq!(password_reset::ask(&api, &address).await.status, 202);
    let code = password_reset::code_sent(&api, &address).await;
    let confirmed = confirm(&api, &address, &code, Some(terms::VERSION)).await;

    assert!(after_the_run.is_empty(), "{after_the_run:?}");
    assert!(recorded.is_empty(), "{recorded:?}");
    assert_eq!(confirmed.status, 204, "{}", confirmed.json());
    assert_eq!(
        terms::acceptances(&api).await,
        [format!("{user} {}", terms::VERSION)]
    );
}

#[tokio::test]
async fn workspaces_024_an_account_without_an_identity_owns_another_before_its_owner_signs_in() {
    let api = Api::new().await;
    let address = mailbox::address("ada");

    let first = operator::run(
        &api,
        AREA,
        &SENDS_EMAIL,
        &["Acme", &address, "Ada Lovelace"],
    )
    .await;
    // The account exists, so the second run needs no name for it.
    let second = operator::run(&api, AREA, &SENDS_EMAIL, &["Globex", &address]).await;

    assert_eq!(first.status.code(), Some(0));
    let created = workspaces(&api).await;
    assert_eq!(created.len(), 2, "{created:?}");
    finished(
        &second,
        AREA,
        &format!(
            "set up the workspace {}, whose owner is the account that holds the address, which \
             has no password yet; its address is told how to set one",
            created[1].0
        ),
        &["Globex", &address],
    );
    let user = reads(&api, "SELECT id::text FROM users").await;
    assert_eq!(user.len(), 1);
    assert_eq!(
        memberships(&api).await,
        [
            format!("{} {} owner", created[0].0, user[0]),
            format!("{} {} owner", created[1].0, user[0])
        ]
    );
    assert_eq!(entries(&api, "user.created").await.0.len(), 1);
}

#[tokio::test]
async fn workspaces_024_an_account_that_a_deletion_takes_while_the_run_waits_leaves_its_address() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let gone = users::without_password(api.database(), &address).await;
    // A deletion of the account that hasn't committed holds its row.
    let mut deletion = api
        .database()
        .holding(&format!("DELETE FROM users WHERE id = '{gone}'"))
        .await;

    let run = tokio::spawn({
        let api = api.clone();
        let address = address.clone();
        async move {
            operator::run(
                &api,
                AREA,
                &SENDS_EMAIL,
                &["Acme", &address, "Ada Lovelace"],
            )
            .await
        }
    });
    query_waits_on_a_lock(api.database(), "FOR NO KEY UPDATE").await;
    execute_on(&mut deletion, "COMMIT").await;
    let run = run.await.unwrap();

    let id = workspaces(&api).await.remove(0).0;
    finished(
        &run,
        AREA,
        &format!("set up the workspace {id}, and created its owner's account"),
        &[&address],
    );
    let user = reads(&api, "SELECT id::text FROM users").await;
    assert_eq!(user.len(), 1);
    assert_ne!(user[0], gone);
    assert_eq!(memberships(&api).await, [format!("{id} {} owner", user[0])]);
}

#[tokio::test]
async fn workspaces_024_an_account_that_changes_its_address_while_the_run_waits_holds_it_no_more() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let moved = users::without_password(api.database(), &address).await;
    // A change of the account's address that hasn't committed holds its row.
    let mut change = api
        .database()
        .holding(&format!(
            "UPDATE users SET email = 'moved-{moved}@example.com' WHERE id = '{moved}'"
        ))
        .await;

    let run = tokio::spawn({
        let api = api.clone();
        let address = address.clone();
        async move {
            operator::run(
                &api,
                AREA,
                &SENDS_EMAIL,
                &["Acme", &address, "Ada Lovelace"],
            )
            .await
        }
    });
    query_waits_on_a_lock(api.database(), "FOR NO KEY UPDATE").await;
    execute_on(&mut change, "COMMIT").await;
    let run = run.await.unwrap();

    // The run created the account that holds the address now, which owns the workspace.
    let id = workspaces(&api).await.remove(0).0;
    finished(
        &run,
        AREA,
        &format!("set up the workspace {id}, and created its owner's account"),
        &[&address],
    );
    let holder = reads(
        &api,
        &format!("SELECT id::text FROM users WHERE email = '{address}'"),
    )
    .await;
    assert_eq!(holder.len(), 1);
    assert_ne!(holder[0], moved);
    assert_eq!(
        memberships(&api).await,
        [format!("{id} {} owner", holder[0])]
    );
}

#[tokio::test]
async fn workspaces_024_an_account_that_signs_in_through_a_provider_alone_has_an_identity() {
    let api = Api::new().await;
    let proved = mailbox::address("ada");
    let ada = users::with_provider_alone(api.database(), &proved, true).await;
    let unproved = mailbox::address("grace");
    users::with_provider_alone(api.database(), &unproved, false).await;

    let owns = operator::run(&api, AREA, &SENDS_EMAIL, &["Acme", &proved]).await;
    let refused_run = operator::run(&api, AREA, &SENDS_EMAIL, &["Globex", &unproved]).await;

    // It signs in, so its email tells it no way to set a password, and an address that it
    // hasn't proved keeps it from owning a workspace, as any account with an identity.
    let id = workspaces(&api).await.remove(0).0;
    finished(
        &owns,
        AREA,
        &format!(
            "set up the workspace {id}, whose owner is the account that holds the address, which \
             is told"
        ),
        &[&proved],
    );
    assert_eq!(memberships(&api).await, [format!("{id} {ada} owner")]);
    refused(
        &refused_run,
        AREA,
        "the account that holds the address hasn't proved it",
        &[&unproved],
    );
}

#[tokio::test]
async fn workspaces_025_with_email_on_a_run_tells_the_address_which_workspace_and_how_to_sign_in() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;

    let run = operator::run(&api, AREA, &SENDS_EMAIL, &["Acme", &address]).await;

    assert_eq!(run.status.code(), Some(0));
    // The job runs for the account that owns the workspace (PLATFORM-013).
    assert_eq!(email_jobs(&api).await, [ada.user_id]);
    let email = told(&api, &address).await;
    for part in [&email.text, &email.html] {
        assert!(part.contains("the workspace Acme for you"), "{part}");
        assert!(part.contains("you are its owner"), "{part}");
        assert!(part.contains("Sign in to AntWorker with"), "{part}");
        assert!(part.contains(&address), "{part}");
        assert!(!part.contains("http"), "{part}");
    }
}

#[tokio::test]
async fn workspaces_025_the_email_tells_an_account_without_an_identity_how_to_set_a_password() {
    let api = Api::new().await;
    let address = mailbox::address("ada");

    let run = operator::run(
        &api,
        AREA,
        &SENDS_EMAIL,
        &["Acme", &address, "Ada Lovelace"],
    )
    .await;

    assert_eq!(run.status.code(), Some(0));
    let user = reads(&api, "SELECT id::text FROM users").await;
    assert_eq!(email_jobs(&api).await, user);
    let email = told(&api, &address).await;
    for part in [&email.text, &email.html] {
        assert!(part.contains("the workspace Acme for you"), "{part}");
        assert!(part.contains("it has no password yet"), "{part}");
        assert!(part.contains("ask for a password reset"), "{part}");
        assert!(part.contains(&address), "{part}");
        assert!(!part.contains("http"), "{part}");
        assert!(mailbox::grouped_code_in(part).is_none(), "{part}");
    }
}

#[tokio::test]
async fn workspaces_025_with_email_off_a_run_enqueues_no_email() {
    let api = Api::without_email().await;
    users::register_unverified(&api, "ada@example.com").await;

    let run = operator::run(&api, AREA, &EMAIL_OFF, &["Acme", "ada@example.com"]).await;

    assert_eq!(run.status.code(), Some(0));
    assert_eq!(
        reads(
            &api,
            "SELECT count(*)::text FROM jobs WHERE kind = 'platform.send_email'"
        )
        .await,
        ["0"]
    );
}

#[tokio::test]
async fn workspaces_026_with_email_off_the_account_that_holds_the_address_owns_the_workspace() {
    let api = Api::without_email().await;
    // With email off, no code proves an address.
    let ada = users::register_unverified(&api, "ada@example.com").await;

    let run = operator::run(&api, AREA, &EMAIL_OFF, &["Acme", "ada@example.com"]).await;

    let id = workspaces(&api).await.remove(0).0;
    finished(
        &run,
        AREA,
        &format!(
            "set up the workspace {id}, whose owner is the account that holds the address; email \
             is off, so its address isn't told"
        ),
        &["Acme", "ada@example.com"],
    );
    assert_eq!(
        memberships(&api).await,
        [format!("{id} {} owner", ada.user_id)]
    );
    assert!(email_jobs(&api).await.is_empty());
    assert_eq!(count(&api, "users").await, "1");
}

#[tokio::test]
async fn workspaces_026_with_email_off_an_account_owns_the_workspace_once_it_proved_its_address() {
    let api = Api::without_email().await;
    // An account that proved its address while email was on, and one whose provider proved it,
    // which signs in through that provider alone.
    let ada = users::register(&api, "ada@example.com").await;
    let grace = users::with_provider_alone(api.database(), "grace@example.com", true).await;

    let password = operator::run(&api, AREA, &EMAIL_OFF, &["Acme", "ada@example.com"]).await;
    let provider = operator::run(&api, AREA, &EMAIL_OFF, &["Globex", "grace@example.com"]).await;

    assert_eq!(password.status.code(), Some(0));
    assert_eq!(provider.status.code(), Some(0));
    let created = workspaces(&api).await;
    assert_eq!(
        memberships(&api).await,
        [
            format!("{} {} owner", created[0].0, ada.user_id),
            format!("{} {grace} owner", created[1].0)
        ]
    );
}

#[tokio::test]
async fn workspaces_026_with_email_off_a_run_creates_no_account_and_takes_none_without_identity() {
    let api = Api::without_email().await;
    users::without_password(api.database(), "grace@example.com").await;

    let nobody = operator::run(
        &api,
        AREA,
        &EMAIL_OFF,
        &["Acme", "ada@example.com", "Ada Lovelace"],
    )
    .await;
    let unsigned = operator::run(&api, AREA, &EMAIL_OFF, &["Globex", "grace@example.com"]).await;

    refused(
        &nobody,
        AREA,
        "no account holds the address, and with email off the subcommand creates none, since its \
         owner could set no password: nothing changed; run it again once the owner has registered",
        &["Acme", "ada@example.com", "Lovelace"],
    );
    refused(
        &unsigned,
        AREA,
        "the account that holds the address has no password and no sign-in provider, and with \
         email off its owner can set no password: nothing changed",
        &["Globex", "grace@example.com"],
    );
    assert_eq!(count(&api, "users").await, "1");
    assert_eq!(count(&api, "workspaces").await, "0");
    assert_eq!(count(&api, "workspace_setups").await, "0");
}

#[tokio::test]
async fn workspaces_027_a_name_that_an_earlier_run_was_given_sets_nothing_up() {
    let api = Api::new().await;
    let ada = mailbox::address("ada");
    let grace = mailbox::address("grace");
    let first = operator::run(
        &api,
        AREA,
        &SENDS_EMAIL,
        &["Acme  Labs", &ada, "Ada Lovelace"],
    )
    .await;
    assert_eq!(first.status.code(), Some(0));
    let audited = count(&api, "audit_entries").await;

    // The same name once it is normalized, for another owner, whose account it would create.
    let again = operator::run(
        &api,
        AREA,
        &SENDS_EMAIL,
        &[" Acme Labs ", &grace, "Grace Hopper"],
    )
    .await;

    refused(
        &again,
        AREA,
        "an earlier run was given the name, and set its workspace up: nothing changed",
        &["Acme", &grace, "Hopper"],
    );
    assert_eq!(count(&api, "workspaces").await, "1");
    assert_eq!(count(&api, "users").await, "1");
    assert_eq!(count(&api, "workspace_memberships").await, "1");
    assert_eq!(count(&api, "audit_entries").await, audited);
    assert_eq!(email_jobs(&api).await.len(), 1);
    assert_eq!(
        reads(&api, "SELECT name FROM workspace_setups").await,
        ["Acme Labs"]
    );
}

#[tokio::test]
async fn workspaces_027_of_two_runs_at_once_with_one_name_one_sets_its_workspace_up() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    // A run that hasn't committed holds the name.
    let mut other = api
        .database()
        .holding(
            "WITH created AS (INSERT INTO workspaces (name) VALUES ('Acme') RETURNING id) \
             INSERT INTO workspace_setups (workspace_id, name) SELECT id, 'Acme' FROM created",
        )
        .await;

    let run = tokio::spawn({
        let api = api.clone();
        let address = address.clone();
        async move {
            operator::run(
                &api,
                AREA,
                &SENDS_EMAIL,
                &["Acme", &address, "Ada Lovelace"],
            )
            .await
        }
    });
    query_waits_on_a_lock(api.database(), "INSERT INTO workspace_setups").await;
    execute_on(&mut other, "COMMIT").await;
    let run = run.await.unwrap();

    refused(
        &run,
        AREA,
        "an earlier run was given the name, and set its workspace up: nothing changed",
        &["Acme", &address],
    );
    assert_eq!(count(&api, "workspaces").await, "1");
    assert_eq!(count(&api, "users").await, "0");
    assert!(email_jobs(&api).await.is_empty());
}

#[tokio::test]
async fn workspaces_027_a_rename_keeps_the_name_used_and_a_deletion_frees_it() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;
    let first = operator::run(&api, AREA, &SENDS_EMAIL, &["Acme", &address]).await;
    assert_eq!(first.status.code(), Some(0));
    let id = workspaces(&api).await.remove(0).0;

    let renamed = workspaces::rename(&api, &ada, &id, "Globex", &[]).await;
    let while_renamed = operator::run(&api, AREA, &SENDS_EMAIL, &["Acme", &address]).await;
    let deleted = api
        .request(http::Method::DELETE, &format!("/v1/workspaces/{id}"))
        .bearer(&ada.access)
        .send()
        .await;
    let once_deleted = operator::run(&api, AREA, &SENDS_EMAIL, &["Acme", &address]).await;

    assert_eq!(renamed.status, 200, "{}", renamed.json());
    refused(
        &while_renamed,
        AREA,
        "an earlier run was given the name",
        &["Acme"],
    );
    assert_eq!(deleted.status, 204);
    assert_eq!(once_deleted.status.code(), Some(0));
    let created = workspaces(&api).await;
    assert_eq!(created.len(), 1, "{created:?}");
    assert_ne!(created[0].0, id);
    assert_eq!(created[0].1, "Acme");
}

#[tokio::test]
async fn workspaces_027_an_export_of_its_only_member_holds_the_name_the_run_was_given() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let ada = users::register(&api, &address).await;
    let grace = users::register(&api, &mailbox::address("grace")).await;
    let run = operator::run(&api, AREA, &SENDS_EMAIL, &["Acme", &address]).await;
    assert_eq!(run.status.code(), Some(0));
    let id = workspaces(&api).await.remove(0).0;
    // A workspace that Ada shares, whose setup her export leaves out.
    let shared = operator::run(&api, AREA, &SENDS_EMAIL, &["Globex", &address]).await;
    assert_eq!(shared.status.code(), Some(0));
    let globex = workspaces(&api).await.remove(1).0;
    crate::support::workspaces::join(api.database(), &globex, &grace.user_id, "member").await;

    // The run's row, at a moment apart from the workspace's creation.
    api.database()
        .owner_executes(&format!(
            "UPDATE workspace_setups SET created_at = '2026-11-01T10:00:00.5Z' \
             WHERE workspace_id = '{id}'"
        ))
        .await;

    let export = built(&api, &ada).await;
    let archive = download(&api, &ada, &export, &[]).await;

    assert_eq!(archive.status, 200);
    let setups = document(&archive.body, "workspaces/workspace_setups.json");
    assert_eq!(
        setups,
        [json!({
            "workspace_id": id,
            "name": "Acme",
            "created_at": "2026-11-01T10:00:00.500000Z",
        })]
    );
}

#[tokio::test]
async fn workspaces_028_what_the_operator_gives_must_name_a_workspace_and_its_owner() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let long = "a".repeat(256);

    let no_name = operator::run(
        &api,
        AREA,
        &SENDS_EMAIL,
        &[" \t ", &address, "Ada Lovelace"],
    )
    .await;
    let long_name =
        operator::run(&api, AREA, &SENDS_EMAIL, &[&long, &address, "Ada Lovelace"]).await;
    let no_address =
        operator::run(&api, AREA, &SENDS_EMAIL, &["Acme", "not an address", "Ada"]).await;
    let no_owner_name = operator::run(&api, AREA, &SENDS_EMAIL, &["Acme", &address, "  "]).await;
    let missing = operator::run(&api, AREA, &SENDS_EMAIL, &["Acme", &address]).await;

    for run in [&no_name, &long_name] {
        refused(
            run,
            AREA,
            "the name given isn't a workspace's name, of 1 to 255 characters: nothing changed",
            &[&address, &long, "Lovelace"],
        );
    }
    refused(
        &no_address,
        AREA,
        "the address given isn't an email address: nothing changed",
        &["Acme", "not an address"],
    );
    refused(
        &no_owner_name,
        AREA,
        "the owner's name given isn't a name, of 1 to 100 characters: nothing changed",
        &["Acme", &address],
    );
    refused(
        &missing,
        AREA,
        "no account holds the address, and the account to create needs its owner's name, which \
         wasn't given: nothing changed",
        &["Acme", &address],
    );
    for table in ["users", "workspaces", "workspace_setups", "audit_entries"] {
        assert_eq!(count(&api, table).await, "0", "{table}");
    }
}

#[tokio::test]
async fn workspaces_028_with_email_on_an_account_that_has_not_proved_its_address_owns_nothing() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    users::register_unverified(&api, &address).await;
    let audited = count(&api, "audit_entries").await;

    let run = operator::run(
        &api,
        AREA,
        &SENDS_EMAIL,
        &["Acme", &address, "Ada Lovelace"],
    )
    .await;

    refused(
        &run,
        AREA,
        "the account that holds the address hasn't proved it, so it may not be its owner's: \
         nothing changed; run it again once the account has proved the address",
        &["Acme", &address],
    );
    assert_eq!(count(&api, "workspaces").await, "0");
    assert_eq!(count(&api, "workspace_setups").await, "0");
    assert_eq!(count(&api, "audit_entries").await, audited);
    assert!(email_jobs(&api).await.is_empty());
}

#[tokio::test]
async fn workspaces_028_an_account_that_takes_the_address_while_the_run_creates_one_stops_it() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    // A registration that hasn't committed holds the address.
    let mut registration = api
        .database()
        .holding(&format!(
            "INSERT INTO users (email, name) VALUES ('{address}', 'Ada Lovelace')"
        ))
        .await;

    let run = tokio::spawn({
        let api = api.clone();
        let address = address.clone();
        async move {
            operator::run(
                &api,
                AREA,
                &SENDS_EMAIL,
                &["Acme", &address, "Ada Lovelace"],
            )
            .await
        }
    });
    query_waits_on_a_lock(api.database(), "INSERT INTO users").await;
    execute_on(&mut registration, "COMMIT").await;
    let run = run.await.unwrap();

    refused(
        &run,
        AREA,
        "an account took the address while the subcommand ran: nothing changed; run it again",
        &["Acme", &address],
    );
    assert_eq!(count(&api, "users").await, "1");
    assert_eq!(count(&api, "workspaces").await, "0");
    assert_eq!(count(&api, "audit_entries").await, "0");
}

/// A reset code that `address` received once a run created its account, for the workspace Acme,
/// and its owner asked for two resets, so that the account holds two codes, with the account's
/// ID.
async fn created_with_a_code(api: &Api, address: &str) -> (String, String) {
    let run = operator::run(api, AREA, &SENDS_EMAIL, &["Acme", address, "Ada Lovelace"]).await;
    assert_eq!(run.status.code(), Some(0));
    let user = one(
        api,
        &format!("SELECT id::text FROM users WHERE email = '{address}'"),
    )
    .await;
    for _ in 0..2 {
        assert_eq!(password_reset::ask(api, address).await.status, 202);
    }
    (user, password_reset::code_sent(api, address).await)
}

/// Confirms the reset of `address`'s password with `code`, naming `version` as the terms of
/// service that its user was shown, or none.
async fn confirm(api: &Api, address: &str, code: &str, version: Option<&str>) -> Response {
    let mut body = json!({ "email": address, "code": code, "password": PASSWORD });
    if let Some(version) = version {
        body["terms_version"] = Value::from(version);
    }
    api.post("/v1/password-resets/confirm", &body).send().await
}

/// What a reset writes, as `<identities> <acceptances> <proved addresses> <reset codes>
/// <entries> <events> <jobs>`.
async fn reset_writes(api: &Api) -> String {
    one(
        api,
        "SELECT (SELECT count(*) FROM identities) || ' ' \
         || (SELECT count(*) FROM terms_acceptances) || ' ' \
         || (SELECT count(*) FROM users WHERE email_verified) || ' ' \
         || (SELECT count(*) FROM verification_codes WHERE purpose = 'password_reset') || ' ' \
         || (SELECT count(*) FROM audit_entries) || ' ' || (SELECT count(*) FROM events) || ' ' \
         || (SELECT count(*) FROM jobs)",
    )
    .await
}

#[tokio::test]
async fn auth_109_the_reset_that_sets_the_first_password_stores_the_account_s_acceptance() {
    let api = terms::naming().await;
    // Another account, which registered, and whose acceptance stays its own.
    let grace = terms::register(&api, &mailbox::address("grace")).await;
    let address = mailbox::address("ada");
    let (ada, code) = created_with_a_code(&api, &address).await;

    let confirmed = confirm(&api, &address, &code, Some(terms::VERSION)).await;
    let signed_in = users::sign_in(&api, &address, PASSWORD).await;

    assert_eq!(confirmed.status, 204, "{}", confirmed.json());
    let version = terms::VERSION;
    let grace = &grace.user_id;
    assert_eq!(
        terms::acceptances(&api).await,
        [format!("{grace} {version}"), format!("{ada} {version}")]
    );
    // Its entry, in her own log with no actor, after the reset's.
    let (recorded, _) = entries(&api, "terms.accepted").await;
    assert_eq!(
        recorded,
        [
            format!("user {grace} {grace} - user {grace} {{\"version\": \"{version}\"}}"),
            format!("user {ada} - - user {ada} {{\"version\": \"{version}\"}}"),
        ]
    );
    let order = reads(
        &api,
        &format!(
            "SELECT action FROM audit_entries WHERE user_id = '{ada}' \
             AND action IN ('password.reset', 'terms.accepted') ORDER BY id"
        ),
    )
    .await;
    assert_eq!(order, ["password.reset", "terms.accepted"]);
    // Its event, to her own streams.
    assert_eq!(
        terms::events(&api).await,
        [
            format!("user {grace} {{\"version\": \"{version}\"}}"),
            format!("user {ada} {{\"version\": \"{version}\"}}"),
        ]
    );
    // The reset gave the account its first way in, with the terms accepted.
    assert_eq!(signed_in.status, 201, "{}", signed_in.json());
    assert_eq!(signed_in.json()["terms_acceptance_due"], false);
}

#[tokio::test]
async fn auth_109_a_first_password_that_names_another_version_or_none_answers_409_and_keeps_its_code()
 {
    let api = terms::naming().await;
    let address = mailbox::address("ada");
    let (ada, code) = created_with_a_code(&api, &address).await;
    let before = reset_writes(&api).await;

    let none = confirm(&api, &address, &code, None).await;
    let another = confirm(&api, &address, &code, Some(terms::CHANGED)).await;
    let after_the_refusals = reset_writes(&api).await;
    // The client shows the terms, and sends the same code again, with the version.
    let accepted = confirm(&api, &address, &code, Some(terms::VERSION)).await;

    terms::refused(&none, "a first password that names no version");
    terms::refused(&another, "a first password that names another version");
    assert_eq!(after_the_refusals, before);
    assert_eq!(accepted.status, 204, "{}", accepted.json());
    assert_eq!(
        terms::acceptances(&api).await,
        [format!("{ada} {}", terms::VERSION)]
    );
}

#[tokio::test]
async fn auth_109_while_the_deployment_names_no_terms_a_first_password_names_none() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let (_, code) = created_with_a_code(&api, &address).await;

    // A code that matches nothing answers as AUTH-038 says, though it names a version.
    let wrong = confirm(
        &api,
        &address,
        &mailbox::other_grouped_code(&code),
        Some(terms::VERSION),
    )
    .await;
    let before = reset_writes(&api).await;
    let named = confirm(&api, &address, &code, Some(terms::VERSION)).await;
    let after_the_refusal = reset_writes(&api).await;
    let none = confirm(&api, &address, &code, None).await;

    assert_eq!(wrong.status, 401, "{}", wrong.json());
    assert_eq!(wrong.json()["code"], "auth.invalid_reset_code");
    terms::refused(
        &named,
        "a first password that names a version where none is in force",
    );
    assert_eq!(after_the_refusal, before);
    assert_eq!(none.status, 204, "{}", none.json());
    assert!(terms::acceptances(&api).await.is_empty());
    assert!(entries(&api, "terms.accepted").await.0.is_empty());
}

#[tokio::test]
async fn auth_109_a_code_that_matches_nothing_answers_as_auth_038_says_whatever_version_it_names() {
    let api = terms::naming().await;
    let address = mailbox::address("ada");
    let (_, code) = created_with_a_code(&api, &address).await;
    let wrong = mailbox::other_grouped_code(&code);

    let none = confirm(&api, &address, &wrong, None).await;
    let another = confirm(&api, &address, &wrong, Some(terms::CHANGED)).await;
    let in_force = confirm(&api, &address, &wrong, Some(terms::VERSION)).await;

    for (refused, what) in [
        (none, "no version"),
        (another, "another version"),
        (in_force, "the version in force"),
    ] {
        assert_eq!(refused.status, 401, "{what}: {}", refused.json());
        assert_eq!(refused.json()["code"], "auth.invalid_reset_code", "{what}");
    }
    assert_eq!(entries(&api, "password_reset.failed").await.0.len(), 3);
    assert_eq!(count(&api, "identities").await, "0");
    assert!(terms::acceptances(&api).await.is_empty());
}

#[tokio::test]
async fn auth_109_a_reset_of_an_account_that_has_a_way_in_compares_no_version_and_accepts_nothing()
{
    // Bob registered with a password, and Grace through a provider, while the deployment named
    // no terms; a deploy then names them.
    let api = Api::new().await;
    let bob = mailbox::address("bob");
    users::register(&api, &bob).await;
    let grace = mailbox::address("grace");
    users::with_provider_alone(api.database(), &grace, true).await;
    let named = terms::changed(&api).await;

    assert_eq!(password_reset::ask(&named, &bob).await.status, 202);
    let code = password_reset::code_sent(&named, &bob).await;
    let in_force = confirm(&named, &bob, &code, Some(terms::CHANGED)).await;
    assert_eq!(password_reset::ask(&named, &bob).await.status, 202);
    let code = password_reset::code_sent(&named, &bob).await;
    let another = confirm(&named, &bob, &code, Some(terms::VERSION)).await;
    assert_eq!(password_reset::ask(&named, &grace).await.status, 202);
    let code = password_reset::code_sent(&named, &grace).await;
    let none = confirm(&named, &grace, &code, None).await;
    // The deployment before the deploy names no terms.
    assert_eq!(password_reset::ask(&api, &bob).await.status, 202);
    let code = password_reset::code_sent(&api, &bob).await;
    let where_none = confirm(&api, &bob, &code, Some(terms::VERSION)).await;

    for (reset, what) in [
        (in_force, "the version in force"),
        (another, "another version"),
        (none, "no version, of an account at a provider"),
        (where_none, "a version, where the deployment names none"),
    ] {
        assert_eq!(reset.status, 204, "{what}: {}", reset.json());
    }
    assert!(terms::acceptances(&named).await.is_empty());
    assert!(entries(&named, "terms.accepted").await.0.is_empty());
    let signed_in = users::sign_in(&named, &grace, PASSWORD).await;
    assert_eq!(signed_in.json()["terms_acceptance_due"], true);
}

#[tokio::test]
async fn auth_109_a_version_that_isn_t_one_answers_400_at_its_field() {
    let api = terms::naming().await;
    let confirmation = json!({
        "email": "ada@example.com",
        "code": "7KQM-2XWD-9RTB-H4NP",
        "password": PASSWORD,
    });

    for version in ["", "2027 01-15", &"a".repeat(65)] {
        let version = json!({ "terms_version": version });
        // Each body breaks its route's documentation, so the tests' check of a request's body
        // is left out.
        let refused = api
            .post_raw(
                "/v1/password-resets/confirm",
                &crate::support::with_fields(confirmation.clone(), version.clone()),
            )
            .send()
            .await;
        assert_eq!(refused.status, 400, "{version}");
        assert_eq!(
            refused.refused_fields(),
            vec![("/terms_version".to_owned(), "invalid_version".to_owned())],
            "{version}"
        );
    }
    // Beside another field that the route refuses, each is reported in the one answer (API-10).
    let refused = api
        .post_raw(
            "/v1/password-resets/confirm",
            &crate::support::with_fields(
                confirmation,
                json!({ "code": "short", "terms_version": "2027 01-15" }),
            ),
        )
        .send()
        .await;
    assert_eq!(refused.status, 400);
    let fields: Vec<String> = refused
        .refused_fields()
        .into_iter()
        .map(|(field, _)| field)
        .collect();
    assert_eq!(fields, ["/code", "/terms_version"]);
    assert_eq!(count(&api, "audit_entries").await, "0");
}
