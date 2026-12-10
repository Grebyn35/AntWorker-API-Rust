//! The `system` module ([spec](../../../../docs/spec/system.md)).

use http::StatusCode;
use serde_json::{Value, json};

use crate::support::{
    Api, Options, TestDatabase,
    users::{self, SignedIn},
};
// part: superadmins
use crate::support::second_factors;
// end part: superadmins

#[tokio::test]
async fn system_001_the_capabilities_list_each_feature_a_deployment_can_turn_off() {
    let api = Api::new().await;

    let response = api.get("/v1/capabilities").send().await;

    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.header("content-type"), "application/json");
    // Email is on, and the members of the template's parts that the fork keeps are as `features`
    // gives them; no version is reported, a deployment that configures no provider lists none
    // (AUTH-081), and one that names no terms of service gives none (ACCOUNTS-035).
    assert_eq!(
        response.json(),
        json!({"features": features(true), "sign_in_providers": [], "terms_of_service": null})
    );
}

#[tokio::test]
async fn system_001_a_feature_turned_off_is_false() {
    let api = Api::without_email().await;

    let response = api.get("/v1/capabilities").send().await;

    assert_eq!(
        response.json(),
        json!({"features": features(false), "sign_in_providers": [], "terms_of_service": null})
    );
}

#[tokio::test]
async fn system_001_the_document_requires_no_member_of_a_part() {
    let api = Api::new().await;

    let features = &api.document()["components"]["schemas"]["Features"];

    // `email` is the one member that no part holds, so a fork without a part reads as the
    // template's document says.
    assert_eq!(features["required"], json!(["email"]));
}

/// The features of the tests' API whose email is `email`: the member of each of the template's
/// parts that changes what a client offers, while the fork keeps it, is `true`, but `false` for a
/// part whose feature a deployment turns off, which the tests' API leaves off (ADR-0118).
fn features(email: bool) -> Value {
    let mut features = serde_json::Map::new();
    features.insert("email".to_owned(), json!(email));
    // part: workspace_creation
    features.insert("workspace_creation".to_owned(), json!(true));
    // end part: workspace_creation
    // part: invitations
    features.insert("invitations".to_owned(), json!(true));
    // end part: invitations
    // part: superadmins
    features.insert("superadmins".to_owned(), json!(true));
    // end part: superadmins
    // part: files
    features.insert("files".to_owned(), json!(true));
    // end part: files
    // part: client_telemetry
    // Off without `CLIENT_TELEMETRY_ENDPOINT`, which the tests' API doesn't set
    // (CLIENT_TELEMETRY-010).
    features.insert("client_telemetry".to_owned(), json!(false));
    // end part: client_telemetry
    Value::Object(features)
}

#[tokio::test]
async fn system_002_seed_refuses_outside_development_before_it_connects() {
    let database = TestDatabase::migrated().await;

    let output = database
        .run_api(
            &["seed"],
            &[
                ("ENVIRONMENT", "production"),
                // A database that no connection reaches: the refusal comes first.
                ("DATABASE_URL", "postgres://app:unused@127.0.0.1:1/none"),
            ],
        )
        .await;
    let test = database
        .run_api(&["seed"], &[("ENVIRONMENT", "test")])
        .await;

    // Production logs JSON lines, and the tests' environment readable text (OBS-01).
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let failure = stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|line| line["message"] == "startup failed");
    assert!(failure.is_some(), "no startup failure in {stdout}");
    let failure = failure.unwrap();
    assert_eq!(failure["startup.area"], "seed");
    assert!(
        failure["exception.message"]
            .as_str()
            .unwrap()
            .starts_with("seed runs only when ENVIRONMENT is development")
    );
    assert_eq!(test.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&test.stdout);
    assert!(
        stdout.contains("seed runs only when ENVIRONMENT is development"),
        "{stdout}"
    );
    assert_eq!(
        database
            .owner_reads("SELECT count(*)::text FROM users")
            .await,
        ["0"]
    );
}

/// Signs in as `email` with `password`, which must succeed, and returns the access token.
async fn sign_in(api: &Api, email: &str, password: &str) -> String {
    let response = users::sign_in(api, email, password).await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.json());
    SignedIn::from(&response).access
}

/// The name and the caller's role of each workspace that `token`'s caller belongs to.
async fn workspaces(api: &Api, token: &str) -> Vec<(String, String)> {
    let response = api.get("/v1/workspaces").bearer(token).send().await;
    let mut workspaces: Vec<(String, String)> = response.json()["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            (
                item["name"].as_str().unwrap().to_owned(),
                item["role"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    workspaces.sort();
    workspaces
}

/// Runs the binary's `seed` in development on `database`, with `settings` added to its own,
/// which must succeed (TEST-03), and returns what it printed.
async fn seeded(database: &TestDatabase, settings: &[(&str, &str)]) -> String {
    let settings: Vec<(&str, &str)> = [("ENVIRONMENT", "development")]
        .into_iter()
        .chain(settings.iter().copied())
        .collect();
    let output = database.run_api(&["seed"], &settings).await;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    stdout
}

/// What follows `text` on the line of `printed`, the seed's output, that holds it.
fn printed_after(printed: &str, text: &str) -> String {
    let rest = printed
        .lines()
        .find_map(|line| line.split_once(text))
        .map(|(_, rest)| rest.trim_end_matches(':').to_owned());
    assert!(rest.is_some(), "no {text:?} in {printed}");
    rest.unwrap()
}

/// Runs the binary's `seed` in development on `database`, which must succeed, and returns the
/// password it printed.
async fn seed(database: &TestDatabase) -> String {
    printed_after(&seeded(database, &[]).await, "with the password ")
}

#[tokio::test]
async fn system_003_seed_registers_its_accounts_through_the_routes() {
    let database = TestDatabase::migrated().await;

    let password = seed(&database).await;

    let api = Api::on(database, Options::default()).await;
    for email in ["owner@example.com", "member@example.com"] {
        sign_in(&api, email, &password).await;
    }
    let names = api
        .database()
        .owner_reads(
            "SELECT name FROM users WHERE email IN \
             ('owner@example.com', 'member@example.com') ORDER BY email",
        )
        .await;
    assert_eq!(names, ["Mia Member", "Olivia Owner"]);
    // Each request went through the pipeline as a client's does, from 127.0.0.1, and recorded
    // and published what a client's does: each registration its entry, and its session's start.
    assert_eq!(
        api.database()
            .owner_reads(
                "SELECT ((SELECT count(*) FROM users) = count(*))::text \
                 || ' ' || host(client.client_ip) || ' ' || client.user_agent \
                 FROM audit_entries entry \
                 JOIN audit_entry_clients client ON client.audit_entry_id = entry.id \
                 WHERE entry.action = 'user.registered' \
                 GROUP BY client.client_ip, client.user_agent"
            )
            .await,
        ["true 127.0.0.1 seed"]
    );
    assert_eq!(
        api.database()
            .owner_reads(
                "SELECT ((SELECT count(DISTINCT user_id) FROM events \
                 WHERE name = 'session.created') = (SELECT count(*) FROM users))::text"
            )
            .await,
        ["true"]
    );
}

// part: workspace_creation
#[tokio::test]
async fn system_008_seed_has_olivia_and_mia_each_create_a_workspace_through_the_route() {
    let database = TestDatabase::migrated().await;

    let password = seed(&database).await;

    let api = Api::on(database, Options::default()).await;
    let olivia = sign_in(&api, "owner@example.com", &password).await;
    let mia = sign_in(&api, "member@example.com", &password).await;
    assert!(
        workspaces(&api, &olivia)
            .await
            .contains(&("Acme".to_owned(), "owner".to_owned()))
    );
    assert!(
        workspaces(&api, &mia)
            .await
            .contains(&("Side Project".to_owned(), "owner".to_owned()))
    );
    // They are the first workspaces that the seed created, Olivia's before Mia's, whatever the
    // steps of other parts create after them.
    assert_eq!(
        api.database()
            .owner_reads("SELECT name FROM workspaces ORDER BY created_at LIMIT 2")
            .await,
        ["Acme", "Side Project"]
    );
    // Each creation went through the pipeline as a client's does: its entry names its creator
    // and its client, and its event its creator's session.
    assert_eq!(
        api.database()
            .owner_reads(
                "SELECT workspace.name || ' ' || actor.email || ' ' || host(client.client_ip) \
                 || ' ' || client.user_agent \
                 FROM audit_entries entry \
                 JOIN workspaces workspace ON workspace.id = entry.workspace_id \
                 JOIN users actor ON actor.id = entry.actor_user_id \
                 JOIN audit_entry_clients client ON client.audit_entry_id = entry.id \
                 WHERE entry.action = 'workspace.created' \
                 AND workspace.name IN ('Acme', 'Side Project') ORDER BY workspace.name"
            )
            .await,
        [
            "Acme owner@example.com 127.0.0.1 seed",
            "Side Project member@example.com 127.0.0.1 seed",
        ]
    );
    assert_eq!(
        api.database()
            .owner_reads(
                "SELECT workspace.name FROM events event \
                 JOIN workspaces workspace \
                 ON workspace.id::text = event.payload->>'workspace_id' \
                 JOIN workspace_memberships membership \
                 ON membership.workspace_id = workspace.id AND membership.role = 'owner' \
                 WHERE event.name = 'membership.created' AND event.user_id = membership.user_id \
                 AND workspace.name IN ('Acme', 'Side Project') ORDER BY workspace.name"
            )
            .await,
        ["Acme", "Side Project"]
    );
}
// end part: workspace_creation

// part: workspace_setup
#[tokio::test]
async fn system_009_seed_sets_a_workspace_up_for_olivia_as_an_operator_s_run_does() {
    let database = TestDatabase::migrated().await;

    let password = seed(&database).await;

    let api = Api::on(database, Options::default()).await;
    let olivia = sign_in(&api, "owner@example.com", &password).await;
    assert!(
        workspaces(&api, &olivia)
            .await
            .contains(&("Acme Labs".to_owned(), "owner".to_owned()))
    );
    // The setup recorded what an operator's run records: the name against a later run, and the
    // workspace's first entry with no actor, no client, and its owner as the target.
    assert_eq!(
        api.database()
            .owner_reads(
                "SELECT setup.name || ' ' || (entry.actor_user_id IS NULL) || ' ' \
                 || target.email || ' ' || (SELECT count(*) FROM audit_entry_clients client \
                 WHERE client.audit_entry_id = entry.id) \
                 FROM workspace_setups setup \
                 JOIN audit_entries entry ON entry.workspace_id = setup.workspace_id \
                 JOIN users target ON target.id = entry.target_user_id \
                 WHERE entry.action = 'workspace.created'"
            )
            .await,
        ["Acme Labs true owner@example.com 0"]
    );
}

#[tokio::test]
async fn system_009_with_email_on_the_setup_takes_olivia_s_proved_address_and_enqueues_its_email() {
    let database = TestDatabase::migrated().await;

    let output = database
        .run_api(
            &["seed"],
            &[("ENVIRONMENT", "development"), ("EMAIL", "smtp")],
        )
        .await;

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        database
            .owner_reads(
                "SELECT (SELECT count(*) FROM workspace_setups)::text || ' ' \
                 || (SELECT count(*) FROM jobs job JOIN users owner ON owner.id = job.user_id \
                 WHERE job.kind = 'platform.send_email' AND owner.email = 'owner@example.com' \
                 AND job.payload::text LIKE '%was set up for you%')"
            )
            .await,
        ["1 1"]
    );
}
// end part: workspace_setup

// part: superadmins
/// Runs the binary's `seed` in development on `database`, which must succeed, and returns the
/// password it printed, and the secret of the authenticator app of the account it made a
/// superadmin. The seed encrypts the secret under the tests' key ring, so the API that a test
/// then runs in process reads it (AUTH-066).
async fn seed_with_a_superadmin(database: &TestDatabase) -> (String, String) {
    let key_ring = [("ENCRYPTION_KEYS", crate::support::api::ENCRYPTION_KEYS)];
    let printed = seeded(database, &key_ring).await;
    let secret = printed_after(
        &printed,
        "superadmin@example.com is a superadmin, and signs in with a code of the authenticator \
         app whose secret is ",
    );
    (printed_after(&printed, "with the password "), secret)
}

#[tokio::test]
async fn system_010_seed_makes_sam_a_superadmin_who_sets_an_app_up_and_creates_a_workspace() {
    let database = TestDatabase::migrated().await;

    let (password, secret) = seed_with_a_superadmin(&database).await;

    let api = Api::on(database, Options::default()).await;
    let db = api.database();
    // The operator's run made Sam a superadmin: its entry has no actor and no client.
    assert_eq!(
        db.owner_reads(
            "SELECT account.email || ' ' || (entry.actor_user_id IS NULL) || ' ' \
             || (SELECT count(*) FROM audit_entry_clients client \
             WHERE client.audit_entry_id = entry.id) \
             FROM superadmins superadmin \
             JOIN users account ON account.id = superadmin.user_id \
             JOIN audit_entries entry ON entry.user_id = account.id \
             WHERE entry.action = 'superadmin.added'"
        )
        .await,
        ["superadmin@example.com true 0"]
    );
    assert_eq!(
        db.owner_reads("SELECT name FROM users WHERE email = 'superadmin@example.com'")
            .await,
        ["Sam Superadmin"]
    );
    // Sam set the app up through the routes, as a client does: each step's entry names them and
    // their client.
    assert_eq!(
        db.owner_reads(
            "SELECT entry.action || ' ' || actor.email || ' ' || host(client.client_ip) || ' ' \
             || client.user_agent \
             FROM audit_entries entry \
             JOIN users actor ON actor.id = entry.actor_user_id \
             JOIN audit_entry_clients client ON client.audit_entry_id = entry.id \
             WHERE entry.action IN ('second_factor.setup_started', 'second_factor.enabled') \
             ORDER BY entry.id"
        )
        .await,
        [
            "second_factor.setup_started superadmin@example.com 127.0.0.1 seed",
            "second_factor.enabled superadmin@example.com 127.0.0.1 seed",
        ]
    );
    // Sam created the workspace through the route, as a superadmin's client does: each of its
    // two entries names them and their client.
    assert_eq!(
        db.owner_reads(
            "SELECT entry.scope || ' ' || actor.email || ' ' || host(client.client_ip) || ' ' \
             || client.user_agent || ' ' || entry.details::text \
             FROM audit_entries entry \
             JOIN workspaces workspace ON workspace.id = entry.resource_id \
             JOIN users actor ON actor.id = entry.actor_user_id \
             JOIN audit_entry_clients client ON client.audit_entry_id = entry.id \
             WHERE entry.action = 'workspace.created' AND workspace.name = 'Acme Holdings' \
             ORDER BY entry.scope"
        )
        .await,
        [
            "user superadmin@example.com 127.0.0.1 seed {\"access\": \"superadmin\"}",
            "workspace superadmin@example.com 127.0.0.1 seed {}",
        ]
    );
    // The secret that the seed printed is the app's: the account signs in with the password
    // and the app's code, and a superadmin's routes then serve it.
    let challenged = users::sign_in(&api, "superadmin@example.com", &password).await;
    assert_eq!(challenged.status, StatusCode::OK, "{}", challenged.json());
    let challenge = challenged.json()["challenge"].as_str().unwrap().to_owned();
    // The seed's confirmation used the step that this code may be of (AUTH-057).
    let user = db
        .owner_reads("SELECT id::text FROM users WHERE email = 'superadmin@example.com'")
        .await
        .remove(0);
    second_factors::forget_steps(&api, &user).await;
    let code = second_factors::code(&api, &secret).await;
    let signed_in = second_factors::complete(&api, &challenge, json!({ "code": code })).await;
    assert_eq!(
        signed_in.status,
        StatusCode::CREATED,
        "{}",
        signed_in.json()
    );
    let sam = SignedIn::from(&signed_in).access;
    let listed = api
        .get("/v1/superadmin/workspaces")
        .bearer(&sam)
        .send()
        .await;
    assert_eq!(listed.status, StatusCode::OK, "{}", listed.json());
}

// part: invitations
#[tokio::test]
async fn system_010_sam_hands_the_workspace_over_to_olivia_and_leaves_it() {
    let database = TestDatabase::migrated().await;

    let (password, _) = seed_with_a_superadmin(&database).await;

    let api = Api::on(database, Options::default()).await;
    let olivia = sign_in(&api, "owner@example.com", &password).await;
    assert!(
        workspaces(&api, &olivia)
            .await
            .contains(&("Acme Holdings".to_owned(), "owner".to_owned()))
    );
    // Sam created the workspace, transferred it to Olivia, whom he invited as an admin, and left
    // it: its log holds his creation, transfer and leaving, and Sam belongs to no workspace.
    assert_eq!(
        api.database()
            .owner_reads(
                "SELECT entry.action || ' ' || actor.email FROM audit_entries entry \
                 JOIN workspaces workspace ON workspace.id = entry.workspace_id \
                 JOIN users actor ON actor.id = entry.actor_user_id \
                 WHERE workspace.name = 'Acme Holdings' AND entry.action IN \
                 ('workspace.created', 'workspace.transferred', 'member.left') ORDER BY entry.id"
            )
            .await,
        [
            "workspace.created superadmin@example.com",
            "workspace.transferred superadmin@example.com",
            "member.left superadmin@example.com",
        ]
    );
    assert_eq!(
        api.database()
            .owner_reads(
                "SELECT count(*)::text FROM workspace_memberships membership \
                 JOIN users account ON account.id = membership.user_id \
                 WHERE account.email = 'superadmin@example.com'"
            )
            .await,
        ["0"]
    );
}
// end part: invitations
// end part: superadmins

#[tokio::test]
async fn system_003_the_subcommand_prints_the_accounts_their_password_and_the_workspaces() {
    let database = TestDatabase::migrated().await;

    let output = database
        .run_api(&["seed"], &[("ENVIRONMENT", "development")])
        .await;

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains(
            "Seeded the database. Sign in as any of these, with the password orchard-lantern-42-violet:"
        ),
        "{stdout}"
    );
    // A line that gives `name`, then `value` and nothing else.
    let printed = |name: &str, value: &str| {
        stdout
            .lines()
            .any(|line| line.trim().strip_prefix(name).map(str::trim_start) == Some(value))
    };
    // Every account the seed registered, with or without the parts it keeps.
    let accounts = database
        .owner_reads("SELECT email || '|' || name FROM users")
        .await;
    assert!(accounts.len() >= 2, "{accounts:?}");
    for account in accounts {
        let (email, name) = account.split_once('|').unwrap();
        assert!(printed(email, name), "{email} in {stdout}");
    }
    for workspace in database
        .owner_reads("SELECT name || '|' || id::text FROM workspaces")
        .await
    {
        let (name, id) = workspace.split_once('|').unwrap();
        assert!(printed(name, id), "{name} in {stdout}");
    }
}

#[tokio::test]
async fn system_006_with_email_on_seed_proves_each_account_s_address() {
    let database = TestDatabase::migrated().await;

    let output = database
        .run_api(
            &["seed"],
            &[("ENVIRONMENT", "development"), ("EMAIL", "smtp")],
        )
        .await;

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let unproven = database
        .owner_reads("SELECT email FROM users WHERE NOT email_verified")
        .await;
    assert!(unproven.is_empty(), "{unproven:?}");
    // Each account confirmed its code through the route, as a client does (AUTH-031).
    assert_eq!(
        database
            .owner_reads(
                "SELECT (SELECT count(*) FROM users)::text || ' ' \
                 || (SELECT count(*) FROM audit_entries WHERE action = 'email.verified')"
            )
            .await,
        database
            .owner_reads(
                "SELECT (SELECT count(*) FROM users)::text || ' ' || (SELECT count(*) FROM users)"
            )
            .await
    );
}

#[tokio::test]
async fn system_012_while_the_deployment_names_its_terms_seed_registers_each_account_with_their_version()
 {
    let database = TestDatabase::migrated().await;

    seeded(
        &database,
        &[
            ("TERMS_VERSION", "2027-01-15"),
            ("TERMS_URL", "https://example.com/terms"),
        ],
    )
    .await;

    // Each account accepted the version as it registered, which records its entry (AUTH-107).
    let accounts = database
        .owner_reads("SELECT count(*)::text FROM users")
        .await
        .remove(0);
    assert_ne!(accounts, "0");
    assert_eq!(
        database
            .owner_reads(
                "SELECT (SELECT count(DISTINCT user_id) FROM terms_acceptances \
                 WHERE terms_version = '2027-01-15')::text || ' ' \
                 || (SELECT count(*) FROM audit_entries WHERE action = 'terms.accepted')"
            )
            .await,
        [format!("{accounts} {accounts}")]
    );
}

#[tokio::test]
async fn system_012_while_the_deployment_names_no_terms_seed_names_none() {
    let database = TestDatabase::migrated().await;

    seed(&database).await;

    assert_eq!(
        database
            .owner_reads("SELECT count(*)::text FROM terms_acceptances")
            .await,
        ["0"]
    );
}

#[tokio::test]
async fn system_006_with_email_off_seed_confirms_nothing() {
    let database = TestDatabase::migrated().await;

    let output = database
        .run_api(
            &["seed"],
            &[("ENVIRONMENT", "development"), ("EMAIL", "off")],
        )
        .await;

    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        database
            .owner_reads(
                "SELECT (SELECT count(*) FROM users WHERE email_verified)::text || ' ' \
                 || (SELECT count(*) FROM jobs WHERE kind = 'auth.send_verification_code')"
            )
            .await,
        ["0 0"]
    );
}

#[tokio::test]
async fn system_004_seed_stops_at_an_account_that_exists_and_changes_nothing_more() {
    let database = TestDatabase::migrated().await;
    seed(&database).await;
    let rows = "SELECT (SELECT count(*) FROM users) || ' ' || (SELECT count(*) FROM workspaces) \
                || ' ' || (SELECT count(*) FROM audit_entries)";
    let before = database.owner_reads(rows).await;

    let again = database
        .run_api(&["seed"], &[("ENVIRONMENT", "development")])
        .await;

    assert_eq!(again.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&again.stdout).contains(
        "owner@example.com is registered already, so this database holds the seed's data"
    ));
    assert_eq!(database.owner_reads(rows).await, before);
}

// part: invitations
#[tokio::test]
async fn system_005_seed_has_olivia_invite_adam_and_mia_who_accept_and_ian_whose_invitation_waits()
{
    let database = TestDatabase::migrated().await;

    let password = seed(&database).await;

    let api = Api::on(database, Options::default()).await;
    let olivia = sign_in(&api, "owner@example.com", &password).await;
    let adam = sign_in(&api, "admin@example.com", &password).await;
    let mia = sign_in(&api, "member@example.com", &password).await;
    let ian = sign_in(&api, "invitee@example.com", &password).await;
    // The first workspace the seed created: the one that Olivia joined first.
    let listed = api
        .get("/v1/workspaces")
        .bearer(&olivia)
        .send()
        .await
        .json();
    let first = listed["items"].as_array().unwrap().last().unwrap();
    let name = first["name"].as_str().unwrap().to_owned();
    let shared = first["id"].as_str().unwrap().to_owned();
    assert_eq!(
        workspaces(&api, &adam).await,
        [(name.clone(), "admin".to_owned())]
    );
    assert!(
        workspaces(&api, &mia)
            .await
            .contains(&(name, "member".to_owned()))
    );
    let members = api
        .get(&format!("/v1/workspaces/{shared}/members"))
        .bearer(&olivia)
        .send()
        .await
        .json();
    let mut roles: Vec<&str> = members["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|member| member["role"].as_str().unwrap())
        .collect();
    roles.sort_unstable();
    assert_eq!(roles, ["admin", "member", "owner"]);
    let pending = api
        .get("/v1/users/me/invitations")
        .bearer(&ian)
        .send()
        .await
        .json();
    assert_eq!(pending["items"].as_array().unwrap().len(), 1);
    assert_eq!(pending["items"][0]["workspace_id"], shared.as_str());
    assert_eq!(pending["items"][0]["role"], "member");
    assert_eq!(pending["items"][0]["inviter_name"], "Olivia Owner");
    // Olivia invited each of them, at the role each holds.
    assert_eq!(
        api.database()
            .owner_reads(
                "SELECT actor.email || ' ' || target.email || ' ' || (entry.details->>'role') \
                 FROM audit_entries entry \
                 JOIN users actor ON actor.id = entry.actor_user_id \
                 JOIN users target ON target.id = entry.target_user_id \
                 WHERE entry.action = 'invitation.created' \
                 AND actor.email = 'owner@example.com' ORDER BY target.email"
            )
            .await,
        [
            "owner@example.com admin@example.com admin",
            "owner@example.com invitee@example.com member",
            "owner@example.com member@example.com member",
        ]
    );
    assert!(workspaces(&api, &ian).await.is_empty());
    assert_eq!(
        api.database()
            .owner_reads(
                "SELECT name FROM users WHERE email IN \
                 ('admin@example.com', 'invitee@example.com') ORDER BY email"
            )
            .await,
        ["Adam Admin", "Ian Invitee"]
    );
}
// end part: invitations

#[tokio::test]
async fn system_007_seed_builds_its_data_while_the_deployment_requires_a_second_factor() {
    let database = TestDatabase::migrated().await;

    let output = database
        .run_api(
            &["seed"],
            &[
                ("ENVIRONMENT", "development"),
                ("SECOND_FACTOR_REQUIRED", "true"),
            ],
        )
        .await;

    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    let password = stdout
        .lines()
        .find_map(|line| line.split_once("with the password "))
        .map(|(_, password)| password.trim_end_matches(':').to_owned())
        .unwrap();
    // Its accounts were served what it sent as them.
    assert_eq!(
        database
            .owner_reads("SELECT (count(*) > 0)::text FROM workspace_memberships")
            .await,
        ["true"]
    );
    // Each account sets an app up at its first sign-in, as one that registered before the
    // deployment turned the requirement on does (AUTH-070).
    let api = Api::on(
        database,
        Options::default().set("SECOND_FACTOR_REQUIRED", true),
    )
    .await;
    let signed_in = users::sign_in(&api, "owner@example.com", &password).await;
    assert_eq!(signed_in.status, 201, "{}", signed_in.json());
    assert_eq!(signed_in.json()["second_factor_setup_required"], true);
}
