//! Inviting someone by email, and the invitee seeing, accepting and declining the invitation
//! (the invitations spec). What a workspace's members do with its invitations is in `managing`.

mod managing;

use serde_json::{Value, json};

use crate::support::{
    Api, Options,
    api::Response,
    execute_on,
    invitations::{accept, accepting, decline, invite},
    mailbox, queries_wait_on_locks, query_waits_on_a_lock, streams,
    users::{self, SignedIn},
    workspaces,
};

/// The caller's invitations, at `query`.
async fn received(api: &Api, user: &SignedIn, query: &str) -> Value {
    let response = api
        .get(&format!("/v1/users/me/invitations{query}"))
        .bearer(&user.access)
        .send()
        .await;
    assert_eq!(response.status, 200);
    response.json()
}

/// A workspace named Acme that `owner` owns, with `others` as its other members.
async fn acme(api: &Api, owner: &SignedIn, others: &[(&SignedIn, &str)]) -> String {
    let mut members = vec![(owner.user_id.as_str(), "owner")];
    members.extend(
        others
            .iter()
            .map(|(user, role)| (user.user_id.as_str(), *role)),
    );
    workspaces::arrange(api.database(), "Acme", &members).await
}

/// How many invitations, audit entries of an `invitation.%` action, events of an `invitation.%`
/// name and jobs the database holds, as `<invitations> <entries> <events> <jobs>`.
async fn written(api: &Api) -> String {
    api.database()
        .owner_reads(
            "SELECT (SELECT count(*) FROM invitations) || ' ' \
             || (SELECT count(*) FROM audit_entries WHERE action LIKE 'invitation.%') || ' ' \
             || (SELECT count(*) FROM events WHERE name LIKE 'invitation.%') || ' ' \
             || (SELECT count(*) FROM jobs)",
        )
        .await
        .remove(0)
}

/// Invites `email` to `workspace` at `role`, as `user`, with `if_match` as the request's
/// `If-Match` (INVITATIONS-018).
async fn invite_if_match(
    api: &Api,
    user: &SignedIn,
    workspace: &str,
    email: &str,
    role: &str,
    if_match: &str,
) -> Response {
    api.post(
        &format!("/v1/workspaces/{workspace}/invitations"),
        &json!({ "email": email, "role": role }),
    )
    .header("if-match", if_match)
    .bearer(&user.access)
    .send()
    .await
}

#[tokio::test]
async fn invitations_001_inviting_an_email_creates_a_pending_invitation_and_enqueues_its_email() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;
    let invitee = mailbox::address("invitee");

    let response = invite(&api, &ada, &workspace, &invitee, "member").await;

    assert_eq!(response.status, 201);
    let body = response.json();
    let id = body["id"].as_str().unwrap();
    assert_eq!(
        response.header("location"),
        format!("/v1/workspaces/{workspace}/invitations/{id}")
    );
    assert_eq!(body["workspace_id"], workspace.as_str());
    assert_eq!(body["email"], invitee.as_str());
    assert_eq!(body["role"], "member");
    assert_eq!(body["inviter_id"], ada.user_id.as_str());
    assert_eq!(response.header("etag"), "\"1\"");
    let db = api.database();
    let stored = db
        .owner_reads(
            "SELECT to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') \
             || ' ' || to_char(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') \
             FROM invitations",
        )
        .await;
    let answered = format!(
        "{} {}",
        body["created_at"].as_str().unwrap(),
        body["expires_at"].as_str().unwrap()
    );
    assert_eq!(stored, [answered]);
    let events = db
        .owner_reads(
            "SELECT name || ' ' || scope || ' ' || workspace_id || ' ' || permission || ' ' \
             || (payload->>'invitation_id') FROM events WHERE name LIKE 'invitation.%'",
        )
        .await;
    assert_eq!(
        events,
        [format!(
            "invitation.created workspace {workspace} invitations.read {id}"
        )]
    );
    let lasts = db
        .owner_reads("SELECT (expires_at - created_at = interval '7 days')::text FROM invitations")
        .await;
    assert_eq!(lasts, ["true"]);
    let entries = db
        .owner_reads(
            "SELECT action || ' ' || scope || ' ' || workspace_id || ' ' || actor_user_id || ' ' \
             || resource_type || ' ' || resource_id || ' ' || details::text || ' ' \
             || coalesce(permission, '-') FROM audit_entries WHERE action LIKE 'invitation.%'",
        )
        .await;
    assert_eq!(
        entries,
        [format!(
            "invitation.created workspace {workspace} {} invitation {id} {{\"role\": \"member\"}} invitations.read",
            ada.user_id
        )]
    );
    let jobs = db
        .owner_reads("SELECT kind || ' ' || workspace_id || ' ' || user_id FROM jobs")
        .await;
    assert_eq!(
        jobs,
        [format!("platform.send_email {workspace} {}", ada.user_id)]
    );
    assert_eq!(api.run_jobs().await, 1);
    assert_eq!(mailbox::to(&invitee).await.len(), 1);
}

#[tokio::test]
async fn invitations_001_an_invitation_that_met_its_invitee_s_deletion_names_no_account() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let carol = users::register(&api, "carol@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;
    let db = api.database();
    // A deletion of the invitee's account that holds the user's row.
    let mut deletion = db
        .holding(&format!("DELETE FROM users WHERE id = '{}'", carol.user_id))
        .await;

    let invited = api.spawn(
        http::Method::POST,
        &format!("/v1/workspaces/{workspace}/invitations"),
        &ada.access,
        Some(json!({ "email": "carol@example.com", "role": "member" })),
    );
    queries_wait_on_locks(db, 1).await;
    execute_on(&mut deletion, "COMMIT").await;
    let (status, body) = invited.await.unwrap();

    // The invitation held the account's row for its entry and its event, and found none once
    // the deletion was in: it reaches whoever registers with the address.
    assert_eq!(status, 201, "{body}");
    let entries = db
        .owner_reads(
            "SELECT action || ' ' || coalesce(target_user_id::text, '-') FROM audit_entries \
             WHERE action LIKE 'invitation.%'",
        )
        .await;
    assert_eq!(entries, ["invitation.created -"]);
    let events = db
        .owner_reads("SELECT name || ' ' || scope FROM events WHERE name LIKE 'invitation.%'")
        .await;
    assert_eq!(events, ["invitation.created workspace"]);
}

#[tokio::test]
async fn invitations_001_with_email_off_the_invitation_is_created_and_nothing_is_enqueued() {
    let api = Api::without_email().await;
    let ada = users::register(&api, "ada@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;

    let response = invite(&api, &ada, &workspace, "bob@example.com", "member").await;

    assert_eq!(response.status, 201);
    let db = api.database();
    assert!(db.owner_reads("SELECT kind FROM jobs").await.is_empty());
    let invitations = db.owner_reads("SELECT email FROM invitations").await;
    assert_eq!(invitations, ["bob@example.com"]);
}

#[tokio::test]
async fn invitations_010_the_invitation_email_reaches_the_invitee_with_both_parts() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;
    let invitee = mailbox::address("invitee");
    invite(&api, &ada, &workspace, &invitee, "member").await;

    api.run_jobs().await;

    let emails = mailbox::to(&invitee).await;
    assert_eq!(emails.len(), 1);
    let email = &emails[0];
    assert_eq!(
        email.subject,
        "Ada Lovelace invited you to Acme on AntWorker"
    );
    for part in [&email.text, &email.html] {
        assert!(part.contains("Ada Lovelace"), "{part}");
        assert!(part.contains("the workspace"), "{part}");
        assert!(part.contains("as a member"), "{part}");
        assert!(part.contains("expires in 7 days"), "{part}");
        assert!(part.contains(&format!("with {invitee}")), "{part}");
    }
}

#[tokio::test]
async fn sec_20_the_invitation_s_subject_holds_the_names_that_users_wrote_encoded_by_the_mail_library()
 {
    let api = Api::new().await;
    let mut body = users::registration("zoe@example.com");
    body["name"] = json!("Zo\u{eb} \u{dc}nal");
    let registered = api.post("/v1/users", &body).send().await;
    assert_eq!(registered.status, 201, "{}", registered.json());
    let zoe = SignedIn::from(&registered);
    users::verified(&api, &zoe.user_id).await;
    let workspace = workspaces::arrange(
        api.database(),
        "Caf\u{e9} \u{dc}nal",
        &[(&zoe.user_id, "owner")],
    )
    .await;
    let invitee = mailbox::address("invitee");
    invite(&api, &zoe, &workspace, &invitee, "member").await;

    api.run_jobs().await;

    let raw = mailbox::raw_to(&invitee).await;
    assert_eq!(raw.len(), 1);
    let (head, _) = raw[0].split_once("\r\n\r\n").unwrap();
    assert!(head.is_ascii(), "{head}");
    let subject = head
        .split("\r\n")
        .find(|line| line.starts_with("Subject:"))
        .expect("a Subject");
    assert!(subject.contains("=?utf-8?"), "an encoded word: {subject}");
    assert_eq!(
        mailbox::to(&invitee).await[0].subject,
        "Zo\u{eb} \u{dc}nal invited you to Caf\u{e9} \u{dc}nal on AntWorker"
    );
}

#[tokio::test]
async fn invitations_001_an_invitation_lasts_the_configured_days() {
    let api = Api::with(Options::default().set("INVITATION_EXPIRY_DAYS", 3)).await;
    let ada = users::register(&api, "ada@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;

    let response = invite(&api, &ada, &workspace, "bob@example.com", "member").await;

    assert_eq!(response.status, 201);
    let lasts = api
        .database()
        .owner_reads("SELECT (expires_at - created_at = interval '3 days')::text FROM invitations")
        .await;
    assert_eq!(lasts, ["true"]);
}

#[tokio::test]
async fn invitations_001_the_role_must_rank_below_the_inviters() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let bob = users::register(&api, "bob@example.com").await;
    let workspace = acme(&api, &ada, &[(&bob, "admin")]).await;

    let admin_as_admin = invite(&api, &bob, &workspace, "carol@example.com", "admin").await;
    let admin_as_owner = invite(&api, &bob, &workspace, "carol@example.com", "owner").await;
    let owner_as_owner = invite(&api, &ada, &workspace, "carol@example.com", "owner").await;
    let admin_as_member = invite(&api, &bob, &workspace, "carol@example.com", "member").await;

    for refused in [&admin_as_admin, &admin_as_owner, &owner_as_owner] {
        assert_eq!(refused.status, 403);
        assert_eq!(refused.json()["code"], "request.permission_denied");
    }
    assert_eq!(admin_as_member.status, 201);
    let db = api.database();
    let invitations = db.owner_reads("SELECT role::text FROM invitations").await;
    assert_eq!(invitations, ["member"]);
    let refusals = db
        .owner_reads("SELECT count(*)::text FROM audit_entries WHERE action = 'access.denied'")
        .await;
    assert_eq!(refusals, ["3"]);
}

#[tokio::test]
async fn api_10_every_field_an_invitation_refuses_is_named() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;

    let refused = api
        .post_raw(
            &format!("/v1/workspaces/{workspace}/invitations"),
            &json!({ "email": "carol", "role": "boss" }),
        )
        .bearer(&ada.access)
        .send()
        .await;

    assert_eq!(
        refused.refused_fields(),
        [("/email", "invalid_email"), ("/role", "invalid")]
            .map(|(field, code)| (field.to_owned(), code.to_owned()))
    );
}

#[tokio::test]
async fn invitations_001_a_retry_with_the_same_key_answers_the_same_invitation_and_sends_one_email()
{
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;
    let path = format!("/v1/workspaces/{workspace}/invitations");
    let body = json!({ "email": "bob@example.com", "role": "member" });

    let first = api
        .post(&path, &body)
        .bearer(&ada.access)
        .header("idempotency-key", "\"invite-bob\"")
        .send()
        .await;
    let retry = api
        .post(&path, &body)
        .bearer(&ada.access)
        .header("idempotency-key", "\"invite-bob\"")
        .send()
        .await;

    assert_eq!(first.status, 201);
    assert_eq!(retry.status, 201);
    assert_eq!(retry.json(), first.json());
    assert_eq!(retry.header("location"), first.header("location"));
    assert_eq!(retry.header("etag"), "\"1\"");
    assert_eq!(retry.header("etag"), first.header("etag"));
    let jobs = api
        .database()
        .owner_reads("SELECT count(*)::text FROM jobs")
        .await;
    assert_eq!(jobs, ["1"]);
}

#[tokio::test]
async fn invitations_002_inviting_a_member_answers_409_and_writes_nothing() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let bob = users::register(&api, "bob@example.com").await;
    let workspace = acme(&api, &ada, &[(&bob, "member")]).await;

    let response = invite(&api, &ada, &workspace, "Bob@Example.com", "member").await;

    assert_eq!(response.status, 409);
    assert_eq!(response.json()["code"], "invitations.already_member");
    assert_eq!(written(&api).await, "0 0 0 0");
}

#[tokio::test]
async fn invitations_002_inviting_while_the_invitee_accepts_answers_409_once_they_joined() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let invitee = users::register(&api, "arranged@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;
    let db = api.database();
    let id = crate::support::invitations::arrange(db, &workspace).await;
    // The workspace's row, which the foreign key of the acceptance's membership reads `FOR KEY
    // SHARE`, once the acceptance has locked the invitation.
    let mut held = db
        .holding(&format!(
            "SELECT id FROM workspaces WHERE id = '{workspace}' FOR UPDATE"
        ))
        .await;

    let accepted = accepting(&api, &invitee, &id);
    query_waits_on_a_lock(db, "INSERT INTO workspace_memberships").await;
    let invited = api.spawn(
        http::Method::POST,
        &format!("/v1/workspaces/{workspace}/invitations"),
        &ada.access,
        Some(json!({ "email": "arranged@example.com", "role": "member" })),
    );
    // The invite waits at the invitation's row, which the acceptance holds.
    query_waits_on_a_lock(db, "INSERT INTO invitations").await;
    execute_on(&mut held, "COMMIT").await;
    let accepted = accepted.await.unwrap();
    let (status, problem) = invited.await.unwrap();

    assert_eq!(accepted.status, 200);
    assert_eq!(status, 409, "{problem}");
    assert_eq!(problem["code"], "invitations.already_member");
    // No invitation is left, and the one entry is the acceptance's.
    assert_eq!(written(&api).await, "0 1 0 0");
}

#[tokio::test]
async fn invitations_003_inviting_again_refreshes_the_invitation_in_place() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let bob = users::register(&api, "bob@example.com").await;
    let workspace = acme(&api, &ada, &[(&bob, "admin")]).await;
    // Bob, an admin, invites at the member role, and Ada, the owner, invites the address again at
    // the admin role, which ranks below hers alone.
    let first = invite(&api, &bob, &workspace, "carol@example.com", "member").await;
    let id = first.json()["id"].as_str().unwrap().to_owned();
    let db = api.database();
    db.owner_executes("UPDATE invitations SET expires_at = now() + interval '1 day'")
        .await;

    let response = invite(&api, &ada, &workspace, "carol@example.com", "admin").await;

    assert_eq!(response.status, 200);
    assert!(response.headers("location").is_empty());
    // The invitation's version moved with the test's change of its expiry, then the refresh.
    assert_eq!(response.header("etag"), "\"3\"");
    let body = response.json();
    assert_eq!(body["id"], id.as_str());
    assert_eq!(body["role"], "admin");
    assert_eq!(body["inviter_id"], ada.user_id.as_str());
    let refreshed = db
        .owner_reads(
            "SELECT (expires_at > now() + interval '6 days')::text || ' ' || role::text \
             || ' ' || inviter_id FROM invitations",
        )
        .await;
    assert_eq!(refreshed, [format!("true admin {}", ada.user_id)]);
    let entries = db
        .owner_reads(
            "SELECT action || ' ' || scope || ' ' || workspace_id || ' ' || actor_user_id || ' ' \
             || resource_type || ' ' || resource_id || ' ' \
             || coalesce(target_user_id::text, '-') || ' ' || details::text || ' ' \
             || coalesce(permission, '-') FROM audit_entries WHERE action LIKE 'invitation.%' \
             ORDER BY created_at, id",
        )
        .await;
    assert_eq!(
        entries,
        [
            format!(
                "invitation.created workspace {workspace} {} invitation {id} - {{\"role\": \"member\"}} invitations.read",
                bob.user_id
            ),
            format!(
                "invitation.updated workspace {workspace} {} invitation {id} - {{\"role\": \"admin\"}} invitations.read",
                ada.user_id
            ),
        ]
    );
    let jobs = db.owner_reads("SELECT count(*)::text FROM jobs").await;
    assert_eq!(jobs, ["2"]);
    let events = db
        .owner_reads(
            "SELECT name || ' ' || scope || ' ' || permission || ' ' \
             || (payload->>'invitation_id') FROM events \
             WHERE name LIKE 'invitation.%' ORDER BY created_at, id",
        )
        .await;
    assert_eq!(
        events,
        [
            format!("invitation.created workspace invitations.read {id}"),
            format!("invitation.updated workspace invitations.read {id}"),
        ]
    );
}

#[tokio::test]
async fn invitations_003_a_refreshed_invitation_lasts_the_configured_days_from_then() {
    let api = Api::with(Options::default().set("INVITATION_EXPIRY_DAYS", 3)).await;
    let ada = users::register(&api, "ada@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;
    invite(&api, &ada, &workspace, "carol@example.com", "member").await;
    let db = api.database();
    db.owner_executes("UPDATE invitations SET expires_at = now() + interval '1 day'")
        .await;

    let response = invite(&api, &ada, &workspace, "carol@example.com", "member").await;

    assert_eq!(response.status, 200);
    let lasts = db
        .owner_reads(
            "SELECT (expires_at BETWEEN now() + interval '2 days 23 hours' \
             AND now() + interval '3 days')::text FROM invitations",
        )
        .await;
    assert_eq!(lasts, ["true"]);
}

#[tokio::test]
async fn invitations_003_an_expired_invitation_is_refreshed_in_place() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;
    let first = invite(&api, &ada, &workspace, "carol@example.com", "member").await;
    let db = api.database();
    db.owner_executes("UPDATE invitations SET expires_at = now() - interval '1 second'")
        .await;

    let response = invite(&api, &ada, &workspace, "carol@example.com", "member").await;

    assert_eq!(response.status, 200);
    assert_eq!(response.json()["id"], first.json()["id"]);
    let renewed = db
        .owner_reads("SELECT (expires_at > now() + interval '6 days')::text FROM invitations")
        .await;
    assert_eq!(renewed, ["true"]);
}

#[tokio::test]
async fn invitations_004_the_caller_lists_their_unexpired_invitations_in_every_workspace() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let carol = users::register(&api, "carol@example.com").await;
    let db = api.database();
    let acme = acme(&api, &ada, &[]).await;
    let globex = workspaces::arrange(db, "Globex", &[(&ada.user_id, "owner")]).await;
    let initech = workspaces::arrange(db, "Initech", &[(&ada.user_id, "owner")]).await;
    let to_acme = invite(&api, &ada, &acme, "carol@example.com", "member")
        .await
        .json();
    let to_globex = invite(&api, &ada, &globex, "carol@example.com", "admin")
        .await
        .json();
    invite(&api, &ada, &initech, "carol@example.com", "member").await;
    invite(&api, &ada, &acme, "dave@example.com", "member").await;
    db.owner_executes(&format!(
        "UPDATE invitations SET expires_at = now() - interval '1 second' \
         WHERE workspace_id = '{initech}'"
    ))
    .await;

    let all = received(&api, &carol, "").await;
    let searched = received(&api, &carol, "?search=glob").await;
    let first_page = received(&api, &carol, "?limit=1").await;

    let items = all["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["id"], to_globex["id"]);
    assert_eq!(items[1]["id"], to_acme["id"]);
    assert_eq!(items[0]["workspace_id"], globex.as_str());
    assert_eq!(items[0]["workspace_name"], "Globex");
    assert_eq!(items[0]["inviter_name"], "Ada Lovelace");
    assert_eq!(items[0]["role"], "admin");
    assert_eq!(items[0]["expires_at"], to_globex["expires_at"]);
    assert_eq!(all["next_cursor"], Value::Null);
    let searched: Vec<_> = searched["items"].as_array().unwrap().iter().collect();
    assert_eq!(searched.len(), 1);
    assert_eq!(searched[0]["workspace_name"], "Globex");
    assert_eq!(first_page["items"].as_array().unwrap().len(), 1);
    let cursor = first_page["next_cursor"].as_str().unwrap();
    let second_page = received(&api, &carol, &format!("?limit=1&cursor={cursor}")).await;
    assert_eq!(second_page["items"][0]["id"], to_acme["id"]);
}

#[tokio::test]
async fn invitations_005_accepting_adds_the_caller_and_deletes_the_invitation() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let carol = users::register(&api, "carol@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;
    let invitation = invite(&api, &ada, &workspace, "carol@example.com", "admin")
        .await
        .json();
    let id = invitation["id"].as_str().unwrap();
    let db = api.database();
    db.owner_executes("DELETE FROM events").await;

    let response = accept(&api, &carol, id).await;

    assert_eq!(response.status, 200);
    assert_eq!(
        response.json(),
        json!({ "workspace_id": workspace, "role": "admin" })
    );
    let members = db
        .owner_reads(&format!(
            "SELECT role::text FROM workspace_memberships WHERE user_id = '{}'",
            carol.user_id
        ))
        .await;
    assert_eq!(members, ["admin"]);
    let left = db
        .owner_reads("SELECT count(*)::text FROM invitations")
        .await;
    assert_eq!(left, ["0"]);
    let entries = db
        .owner_reads(
            "SELECT scope || ' ' || workspace_id || ' ' || actor_user_id || ' ' || resource_type \
             || ' ' || resource_id || ' ' || coalesce(target_user_id::text, '-') || ' ' \
             || details::text || ' ' || coalesce(permission, '-') FROM audit_entries \
             WHERE action = 'invitation.accepted'",
        )
        .await;
    assert_eq!(
        entries,
        [format!(
            "workspace {workspace} {} invitation {id} - {{}} members.read",
            carol.user_id
        )]
    );
    let events = db
        .owner_reads(
            "SELECT name || ' ' || scope || ' ' || coalesce(permission, '-') || ' ' || payload::text \
             FROM events ORDER BY created_at, id",
        )
        .await;
    assert_eq!(
        events,
        [
            format!(
                "member.joined workspace members.read {{\"user_id\": \"{}\", \"workspace_id\": \"{workspace}\"}}",
                carol.user_id
            ),
            format!(
                "membership.created user - {{\"session_id\": \"{}\", \"workspace_id\": \"{workspace}\"}}",
                carol.session_id
            ),
        ]
    );
}

#[tokio::test]
async fn invitations_006_an_expired_invitation_answers_422() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let carol = users::register(&api, "carol@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;
    let invitation = invite(&api, &ada, &workspace, "carol@example.com", "member")
        .await
        .json();
    let db = api.database();
    db.owner_executes("UPDATE invitations SET expires_at = now() - interval '1 second'")
        .await;

    let response = accept(&api, &carol, invitation["id"].as_str().unwrap()).await;

    assert_eq!(response.status, 422);
    assert_eq!(response.json()["code"], "invitations.expired");
    assert_eq!(
        response.json()["detail"],
        "Ask a member of the workspace to invite you again."
    );
    let members = db
        .owner_reads("SELECT count(*)::text FROM workspace_memberships")
        .await;
    assert_eq!(members, ["1"]);
}

#[tokio::test]
async fn invitations_006_accepting_while_a_member_answers_409_and_changes_nothing() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let carol = users::register(&api, "carol@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;
    let invitation = invite(&api, &ada, &workspace, "carol@example.com", "admin")
        .await
        .json();
    let db = api.database();
    workspaces::join(db, &workspace, &carol.user_id, "member").await;

    let response = accept(&api, &carol, invitation["id"].as_str().unwrap()).await;

    assert_eq!(response.status, 409);
    assert_eq!(response.json()["code"], "invitations.already_member");
    let role = db
        .owner_reads(&format!(
            "SELECT role::text FROM workspace_memberships WHERE user_id = '{}'",
            carol.user_id
        ))
        .await;
    assert_eq!(role, ["member"]);
    let left = db
        .owner_reads("SELECT count(*)::text FROM invitations")
        .await;
    assert_eq!(left, ["1"]);
}

#[tokio::test]
async fn invitations_006_an_invitation_not_addressed_to_the_caller_answers_404() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let dave = users::register(&api, "dave@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;
    let invitation = invite(&api, &ada, &workspace, "carol@example.com", "member")
        .await
        .json();

    let not_theirs = accept(&api, &dave, invitation["id"].as_str().unwrap()).await;
    let not_a_uuid = accept(&api, &dave, "not-a-uuid").await;

    for response in [not_theirs, not_a_uuid] {
        assert_eq!(response.status, 404);
        assert_eq!(response.json()["code"], "invitations.not_found");
    }
    let left = api
        .database()
        .owner_reads("SELECT count(*)::text FROM invitations")
        .await;
    assert_eq!(left, ["1"]);
}

#[tokio::test]
async fn invitations_007_the_job_runs_every_hour() {
    let api = Api::new().await;

    let interval = api.interval("invitations.expire");

    assert_eq!(interval, crate::support::jobs::HOUR);
}

#[tokio::test]
async fn invitations_007_the_periodic_job_deletes_expired_invitations_of_every_workspace() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let db = api.database();
    let acme = acme(&api, &ada, &[]).await;
    let globex = workspaces::arrange(db, "Globex", &[(&ada.user_id, "owner")]).await;
    for workspace in [&acme, &globex] {
        invite(&api, &ada, workspace, "carol@example.com", "member").await;
        invite(&api, &ada, workspace, "dave@example.com", "member").await;
    }
    db.owner_executes(
        "UPDATE invitations SET expires_at = now() - interval '1 second' \
         WHERE email = 'carol@example.com'",
    )
    .await;

    api.run_periodic("invitations.expire").await;

    let left = db
        .owner_reads("SELECT DISTINCT email FROM invitations")
        .await;
    assert_eq!(left, ["dave@example.com"]);
    let entries = db
        .owner_reads("SELECT count(*)::text FROM audit_entries WHERE action LIKE '%deleted'")
        .await;
    assert_eq!(entries, ["0"]);
}

#[tokio::test]
async fn invitations_008_an_invitee_with_an_account_receives_invitation_received() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let carol = users::register(&api, "carol@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;
    let db = api.database();
    db.owner_executes("DELETE FROM events").await;

    let to_carol = invite(&api, &ada, &workspace, "carol@example.com", "member")
        .await
        .json();
    invite(&api, &ada, &workspace, "carol@example.com", "admin").await;
    invite(&api, &ada, &workspace, "nobody@example.com", "member").await;

    let events = db
        .owner_reads(
            "SELECT name || ' ' || user_id || ' ' || payload::text FROM events \
             WHERE scope = 'user'",
        )
        .await;
    let received = format!(
        "invitation.received {} {{\"workspace_id\": \"{workspace}\", \"invitation_id\": \"{}\"}}",
        carol.user_id,
        to_carol["id"].as_str().unwrap()
    );
    assert_eq!(events, [received.clone(), received]);
}

#[tokio::test]
async fn invitations_001_an_invitation_lasts_1_to_90_days() {
    for days in [0, 91] {
        let refused =
            crate::support::api::refusal(&Options::default().set("INVITATION_EXPIRY_DAYS", days));

        assert_eq!(
            refused,
            "INVITATION_EXPIRY_DAYS must be a whole number from 1 to 90"
        );
    }
}

#[tokio::test]
async fn invitations_004_a_page_boundary_between_invitations_created_at_once_loses_none() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let carol = users::register(&api, "carol@example.com").await;
    let db = api.database();
    for name in ["Acme", "Globex", "Initech"] {
        let workspace = workspaces::arrange(db, name, &[(&ada.user_id, "owner")]).await;
        invite(&api, &ada, &workspace, "carol@example.com", "member").await;
    }
    db.owner_executes("UPDATE invitations SET created_at = '2026-11-01T12:00:00Z'")
        .await;

    let mut seen = Vec::new();
    let mut query = "?limit=1".to_owned();
    loop {
        let page = received(&api, &carol, &query).await;
        for item in page["items"].as_array().unwrap() {
            seen.push(item["workspace_name"].as_str().unwrap().to_owned());
        }
        match page["next_cursor"].as_str() {
            Some(cursor) => query = format!("?limit=1&cursor={cursor}"),
            None => break,
        }
    }

    seen.sort();
    assert_eq!(seen, ["Acme", "Globex", "Initech"]);
}

#[tokio::test]
async fn invitations_004_a_search_pages_through_its_matches() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let carol = users::register(&api, "carol@example.com").await;
    let db = api.database();
    for name in ["Alpha One", "Beta", "Alpha Two"] {
        let workspace = workspaces::arrange(db, name, &[(&ada.user_id, "owner")]).await;
        invite(&api, &ada, &workspace, "carol@example.com", "member").await;
    }

    let first = received(&api, &carol, "?search=alpha&limit=1").await;
    let cursor = first["next_cursor"].as_str().unwrap();
    let second = received(
        &api,
        &carol,
        &format!("?search=alpha&limit=1&cursor={cursor}"),
    )
    .await;

    assert_eq!(first["items"][0]["workspace_name"], "Alpha Two");
    assert_eq!(second["items"][0]["workspace_name"], "Alpha One");
    assert_eq!(second["items"].as_array().unwrap().len(), 1);
    assert_eq!(second["next_cursor"], Value::Null);
}

#[tokio::test]
async fn invitations_007_a_second_run_of_the_sweep_changes_nothing_more() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let db = api.database();
    let workspace = acme(&api, &ada, &[]).await;
    invite(&api, &ada, &workspace, "carol@example.com", "member").await;
    invite(&api, &ada, &workspace, "dave@example.com", "member").await;
    db.owner_executes(
        "UPDATE invitations SET expires_at = now() - interval '1 second' \
         WHERE email = 'carol@example.com'",
    )
    .await;
    api.run_periodic("invitations.expire").await;
    let once = db.owner_reads("SELECT email FROM invitations").await;

    api.run_periodic("invitations.expire").await;

    assert_eq!(db.owner_reads("SELECT email FROM invitations").await, once);
    assert_eq!(once, ["dave@example.com"]);
}

#[tokio::test]
async fn invitations_009_beyond_its_limit_a_member_s_invitation_answers_429() {
    let options = Options::default()
        .set("INVITATION_LIMIT", 3)
        .set("INVITATION_WINDOW_SECONDS", 60);
    let api = Api::with(options).await;
    let ada = users::register(&api, "ada@example.com").await;
    let bob = users::register(&api, "bob@example.com").await;
    let workspace = acme(&api, &ada, &[(&bob, "member")]).await;

    // A request refused for its fields isn't counted; one that answers otherwise is.
    let invalid = api
        .post_raw(
            &format!("/v1/workspaces/{workspace}/invitations"),
            &json!({ "email": "carol@example.com", "role": "boss" }),
        )
        .bearer(&ada.access)
        .send()
        .await;
    let member = invite(&api, &ada, &workspace, "bob@example.com", "member").await;
    let owner = invite(&api, &ada, &workspace, "carol@example.com", "owner").await;
    let fourth = invite(&api, &ada, &workspace, "dave@example.com", "member").await;
    let fifth = invite(&api, &ada, &workspace, "erin@example.com", "member").await;

    assert_eq!(invalid.status, 400);
    assert_eq!(member.status, 409);
    assert_eq!(owner.status, 403);
    assert_eq!(fourth.status, 201);
    assert_eq!(fifth.status, 429);
    assert_eq!(fifth.json()["code"], "request.rate_limited");
    assert!(
        fifth
            .header("ratelimit-policy")
            .starts_with("\"invitation\";q=3;w=60")
    );
    let invited = api
        .database()
        .owner_reads("SELECT email FROM invitations")
        .await;
    assert_eq!(invited, ["dave@example.com"]);
    // The fourth request's invitation, entry, event and email's job alone.
    assert_eq!(written(&api).await, "1 1 1 1");
}

#[tokio::test]
async fn invitations_009_each_member_s_requests_count_in_a_bucket_of_their_own() {
    let options = Options::default()
        .set("INVITATION_LIMIT", 1)
        .set("INVITATION_WINDOW_SECONDS", 60);
    let api = Api::with(options).await;
    let ada = users::register(&api, "ada@example.com").await;
    let bob = users::register(&api, "bob@example.com").await;
    let workspace = acme(&api, &ada, &[(&bob, "admin")]).await;

    let ada_first = invite(&api, &ada, &workspace, "carol@example.com", "member").await;
    let ada_second = invite(&api, &ada, &workspace, "dave@example.com", "member").await;
    let bob_first = invite(&api, &bob, &workspace, "erin@example.com", "member").await;

    assert_eq!(ada_first.status, 201);
    assert_eq!(ada_second.status, 429);
    assert_eq!(bob_first.status, 201);
}

#[tokio::test]
async fn invitations_009_a_request_refused_for_its_idempotency_key_counts_in_no_member_s_bucket() {
    let options = Options::default()
        .set("INVITATION_LIMIT", 1)
        .set("INVITATION_WINDOW_SECONDS", 60);
    let api = Api::with(options).await;
    let ada = users::register(&api, "ada@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;

    // Valid fields, and a key that is no quoted string (PLATFORM-037).
    let malformed = api
        .post(
            &format!("/v1/workspaces/{workspace}/invitations"),
            &json!({ "email": "carol@example.com", "role": "member" }),
        )
        .bearer(&ada.access)
        .header("idempotency-key", "k-1")
        .send()
        .await;
    let invited = invite(&api, &ada, &workspace, "dave@example.com", "member").await;

    assert_eq!(malformed.status, 400);
    assert_eq!(malformed.json()["code"], "request.invalid_idempotency_key");
    assert_eq!(invited.status, 201);
    // The second request's invitation, entry, event and email's job alone.
    assert_eq!(written(&api).await, "1 1 1 1");
}

#[tokio::test]
async fn invitations_009_a_request_refused_for_its_body_counts_in_no_member_s_bucket() {
    let options = Options::default()
        .set("INVITATION_LIMIT", 1)
        .set("INVITATION_WINDOW_SECONDS", 60);
    let api = Api::with(options).await;
    let ada = users::register(&api, "ada@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;

    let not_json = api
        .request(
            http::Method::POST,
            &format!("/v1/workspaces/{workspace}/invitations"),
        )
        .header("content-type", "application/json")
        .body("{")
        .bearer(&ada.access)
        .send()
        .await;
    let invited = invite(&api, &ada, &workspace, "dave@example.com", "member").await;

    assert_eq!(not_json.status, 400);
    assert_eq!(not_json.json()["code"], "request.invalid_body");
    assert_eq!(invited.status, 201);
    // The second request's invitation, entry, event and email's job alone.
    assert_eq!(written(&api).await, "1 1 1 1");
}

#[tokio::test]
async fn invitations_009_a_request_that_platform_054_refuses_counts_in_no_member_s_bucket() {
    let options = Options::default()
        .set("INVITATION_LIMIT", 1)
        .set("INVITATION_WINDOW_SECONDS", 60)
        .set("RATE_LIMIT_IP_REQUESTS", 2);
    let api = Api::with(options).await;
    let ada = users::register(&api, "ada@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;
    let full = "192.0.2.7:1";
    for _ in 0..2 {
        api.get("/v1/capabilities").from(full).send().await;
    }
    let invite_from = |peer: &str| {
        api.post(
            &format!("/v1/workspaces/{workspace}/invitations"),
            &json!({ "email": "carol@example.com", "role": "member" }),
        )
        .bearer(&ada.access)
        .from(peer)
        .send()
    };

    let refused = invite_from(full).await;
    let invited = invite_from("192.0.2.8:1").await;

    assert_eq!(refused.status, 429);
    assert!(refused.header("ratelimit-policy").starts_with("\"ip\";"));
    assert_eq!(invited.status, 201);
    // The second request's invitation, entry, event and email's job alone.
    assert_eq!(written(&api).await, "1 1 1 1");
}

#[tokio::test]
async fn invitations_009_by_default_a_member_may_invite_100_times_an_hour() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;

    let invited = invite(&api, &ada, &workspace, "carol@example.com", "member").await;

    assert_eq!(invited.status, 201);
    assert_eq!(
        invited.header("ratelimit-policy"),
        "\"invitation\";q=100;w=3600"
    );
}

#[tokio::test]
async fn invitations_009_the_limit_and_its_window_are_checked() {
    for (setting, value, refused) in [
        (
            "INVITATION_LIMIT",
            0,
            "INVITATION_LIMIT must be a whole number from 1 to 100000",
        ),
        (
            "INVITATION_LIMIT",
            100_001,
            "INVITATION_LIMIT must be a whole number from 1 to 100000",
        ),
        (
            "INVITATION_WINDOW_SECONDS",
            0,
            "INVITATION_WINDOW_SECONDS must be a whole number from 1 to 86400",
        ),
        (
            "INVITATION_WINDOW_SECONDS",
            86_401,
            "INVITATION_WINDOW_SECONDS must be a whole number from 1 to 86400",
        ),
    ] {
        let refusal = crate::support::api::refusal(&Options::default().set(setting, value));

        assert_eq!(refusal, refused);
    }
}

#[tokio::test]
async fn sec_19_member_joined_reaches_the_members_and_no_replay_from_before_joining() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let grace = users::register(&api, "grace@example.com").await;
    let carol = users::register(&api, "carol@example.com").await;
    let dan = users::register(&api, "dan@example.com").await;
    // Every role holds members.read, which member.joined requires: no member lacks it.
    let workspace = acme(&api, &ada, &[(&grace, "member")]).await;
    let invitation = invite(&api, &ada, &workspace, "carol@example.com", "member")
        .await
        .json();
    let mut owner = streams::connect(&api, &ada.access, None).await;
    owner.opened().await;
    let mut member = streams::connect(&api, &grace.access, None).await;
    member.opened().await;
    // Dan's last event is his own invitation, from before Carol joins and before he does, which
    // he reads from his stream.
    let mut first = streams::connect(&api, &dan.access, None).await;
    first.opened().await;
    let welcome = invite(&api, &ada, &workspace, "dan@example.com", "member")
        .await
        .json();
    let received = first.event().await;
    assert_eq!(received.event.as_deref(), Some("invitation.received"));
    let resume = received.id;
    drop(first);

    let accepted = accept(&api, &carol, invitation["id"].as_str().unwrap()).await;
    let joined = accept(&api, &dan, welcome["id"].as_str().unwrap()).await;
    let mut later = streams::connect(&api, &dan.access, resume.as_deref()).await;
    later.opened().await;
    let replayed = [later.event().await, later.event().await];

    assert_eq!(accepted.status, 200);
    assert_eq!(joined.status, 200);
    for stream in [&mut owner, &mut member] {
        // Dan's invitation came after the streams opened (INVITATIONS-001).
        let invited = stream.event().await;
        assert_eq!(invited.event.as_deref(), Some("invitation.created"));
        assert_eq!(invited.payload()["invitation_id"], welcome["id"]);
        let frame = stream.event().await;
        assert_eq!(frame.event.as_deref(), Some("member.joined"));
        assert_eq!(frame.payload()["user_id"], carol.user_id.as_str());
    }
    // Carol's joining came before Dan's membership, so his replay holds only his own.
    let names: Vec<_> = replayed.iter().map(|frame| frame.event.clone()).collect();
    assert_eq!(
        names,
        [
            Some("member.joined".to_owned()),
            Some("membership.created".to_owned())
        ]
    );
    assert_eq!(replayed[0].payload()["user_id"], dan.user_id.as_str());
}

#[tokio::test]
async fn invitations_017_declining_deletes_the_invitation_records_and_publishes() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let carol = users::register(&api, "carol@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;
    let invitation = invite(&api, &ada, &workspace, "carol@example.com", "member")
        .await
        .json();
    let id = invitation["id"].as_str().unwrap();
    let db = api.database();
    db.owner_executes("UPDATE invitations SET expires_at = now() - interval '1 second'")
        .await;
    db.owner_executes("DELETE FROM events").await;
    // Another client of Carol's, which lists the invitation.
    let mut stream = streams::opened(&api, &carol).await;

    let response = decline(&api, &carol, id).await;
    let told = stream.event().await;
    let again = decline(&api, &carol, id).await;

    assert_eq!(response.status, 204);
    assert_eq!(told.event.as_deref(), Some("invitation.turned_down"));
    assert_eq!(
        told.payload(),
        &json!({ "invitation_id": id, "workspace_id": workspace })
    );
    assert!(
        db.owner_reads("SELECT id FROM invitations")
            .await
            .is_empty()
    );
    let entries = db
        .owner_reads(
            "SELECT action || ' ' || scope || ' ' || workspace_id || ' ' || actor_user_id || ' ' \
             || resource_type || ' ' || resource_id || ' ' \
             || coalesce(target_user_id::text, '-') || ' ' || details::text || ' ' \
             || coalesce(permission, '-') FROM audit_entries WHERE action = 'invitation.declined'",
        )
        .await;
    assert_eq!(
        entries,
        [format!(
            "invitation.declined workspace {workspace} {} invitation {id} - {{}} invitations.read",
            carol.user_id
        )]
    );
    // The members' event in the workspace, then the invitee's own, to her alone.
    let events = db
        .owner_reads(
            "SELECT name || ' ' || coalesce(workspace_id::text, '-') || ' ' \
             || coalesce(user_id::text, '-') || ' ' || coalesce(permission, '-') || ' ' \
             || payload::text FROM events ORDER BY position",
        )
        .await;
    let payload = format!("{{\"workspace_id\": \"{workspace}\", \"invitation_id\": \"{id}\"}}");
    assert_eq!(
        events,
        [
            format!("invitation.declined {workspace} - invitations.read {payload}"),
            format!("invitation.turned_down - {} - {payload}", carol.user_id),
        ]
    );
    assert_eq!(again.status, 404);
    assert_eq!(again.json()["code"], "invitations.not_found");
}

#[tokio::test]
async fn invitations_017_declining_an_invitation_that_lasts_reaches_the_invitee_s_streams_too() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let carol = users::register(&api, "carol@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;
    let invitation = invite(&api, &ada, &workspace, "carol@example.com", "member")
        .await
        .json();
    let id = invitation["id"].as_str().unwrap();
    // Another client of Carol's, opened once the invitation had reached her.
    let mut stream = streams::opened(&api, &carol).await;

    let response = decline(&api, &carol, id).await;
    let told = stream.event().await;

    assert_eq!(response.status, 204);
    assert_eq!(told.event.as_deref(), Some("invitation.turned_down"));
    assert_eq!(
        told.payload(),
        &json!({ "invitation_id": id, "workspace_id": workspace })
    );
}

#[tokio::test]
async fn invitations_017_an_invitation_that_another_decline_deleted_while_this_one_waited_answers_404()
 {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let carol = users::register(&api, "carol@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;
    let invitation = invite(&api, &ada, &workspace, "carol@example.com", "member")
        .await
        .json();
    let id = invitation["id"].as_str().unwrap();
    let db = api.database();
    db.owner_executes("DELETE FROM events").await;
    // Another decline of hers, which has deleted the invitation and not yet committed: this one
    // found the invitation, then waits for that delete.
    let mut other = db
        .holding(&format!("DELETE FROM invitations WHERE id = '{id}'"))
        .await;
    let release = async {
        query_waits_on_a_lock(db, "DELETE FROM invitations").await;
        execute_on(&mut other, "COMMIT").await;
    };

    let (declined, ()) = tokio::join!(decline(&api, &carol, id), release);

    assert_eq!(declined.status, 404);
    assert_eq!(declined.json()["code"], "invitations.not_found");
    // The other decline's deletion went with no entry or event of its own here, and this one
    // added none.
    assert!(
        db.owner_reads("SELECT id FROM audit_entries WHERE action = 'invitation.declined'")
            .await
            .is_empty()
    );
    assert!(db.owner_reads("SELECT id FROM events").await.is_empty());
}

#[tokio::test]
async fn invitations_017_an_invitation_not_addressed_to_the_caller_answers_404() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let dave = users::register(&api, "dave@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;
    let invitation = invite(&api, &ada, &workspace, "carol@example.com", "member")
        .await
        .json();

    let to_another = decline(&api, &dave, invitation["id"].as_str().unwrap()).await;
    let no_id = decline(&api, &dave, "not-an-id").await;

    for response in [&to_another, &no_id] {
        assert_eq!(response.status, 404);
        assert_eq!(response.json()["code"], "invitations.not_found");
    }
    let left = api
        .database()
        .owner_reads("SELECT email FROM invitations")
        .await;
    assert_eq!(left, ["carol@example.com"]);
}

#[tokio::test]
async fn invitations_007_the_sweep_leaves_an_invitation_renewed_while_it_waited() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;
    invite(&api, &ada, &workspace, "carol@example.com", "member").await;
    let db = api.database();
    db.owner_executes("UPDATE invitations SET expires_at = now() - interval '1 second'")
        .await;
    // A renewal, as sending the invitation again makes, which commits while the sweep waits for
    // the invitation's lock.
    let mut renewing = db
        .holding("UPDATE invitations SET expires_at = now() + interval '7 days'")
        .await;

    let sweep = api.run_periodic("invitations.expire");
    let release = async {
        queries_wait_on_locks(db, 1).await;
        execute_on(&mut renewing, "COMMIT").await;
    };
    tokio::join!(sweep, release);

    let left = db.owner_reads("SELECT email FROM invitations").await;
    assert_eq!(left, ["carol@example.com"]);
}

#[tokio::test]
async fn invitations_007_a_batch_that_a_renewal_shortened_but_not_emptied_ends_no_run() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;
    invite(&api, &ada, &workspace, "carol@example.com", "member").await;
    let db = api.database();
    // Carol's invitation expired first, so the first batch holds it, with 999 of the 1,001 others.
    db.owner_executes("UPDATE invitations SET expires_at = now() - interval '2 days'")
        .await;
    db.owner_executes(&format!(
        "INSERT INTO invitations (workspace_id, email, role, expires_at) \
         SELECT '{workspace}', 'expired-' || n || '@example.com', 'member', \
         now() - interval '1 day' FROM generate_series(1, 1001) AS n"
    ))
    .await;
    let mut renewing = db
        .holding(
            "UPDATE invitations SET expires_at = now() + interval '7 days' \
             WHERE email = 'carol@example.com'",
        )
        .await;

    let sweep = api.run_periodic("invitations.expire");
    let release = async {
        queries_wait_on_locks(db, 1).await;
        execute_on(&mut renewing, "COMMIT").await;
    };
    tokio::join!(sweep, release);

    let left = db.owner_reads("SELECT email FROM invitations").await;
    assert_eq!(left, ["carol@example.com"]);
}

#[tokio::test]
async fn invitations_018_a_refresh_whose_if_match_is_stale_answers_412_and_changes_nothing() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;
    let read = invite(&api, &ada, &workspace, "carol@example.com", "member").await;
    let db = api.database();
    // A change made since the client read the invitation, which moves its version past the tag
    // the client holds.
    db.owner_executes("UPDATE invitations SET expires_at = now() + interval '1 day'")
        .await;
    let before = written(&api).await;

    let response = invite_if_match(
        &api,
        &ada,
        &workspace,
        "carol@example.com",
        "admin",
        read.header("etag"),
    )
    .await;

    assert_eq!(response.status, 412);
    assert_eq!(response.json()["code"], "request.precondition_failed");
    let row = db
        .owner_reads(
            "SELECT role::text || ' ' || version || ' ' \
             || (expires_at < now() + interval '2 days')::text FROM invitations",
        )
        .await;
    assert_eq!(row, ["member 2 true"]);
    assert_eq!(before, "1 1 1 1");
    assert_eq!(written(&api).await, before);
}

#[tokio::test]
async fn invitations_018_a_refresh_whose_if_match_names_its_version_refreshes_it() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;
    let read = invite(&api, &ada, &workspace, "carol@example.com", "member").await;

    let response = invite_if_match(
        &api,
        &ada,
        &workspace,
        "carol@example.com",
        "admin",
        read.header("etag"),
    )
    .await;

    assert_eq!(response.status, 200);
    assert_eq!(response.json()["id"], read.json()["id"]);
    assert_eq!(response.json()["role"], "admin");
    assert_eq!(response.header("etag"), "\"2\"");
}

#[tokio::test]
async fn invitations_018_an_if_match_for_an_address_without_an_invitation_answers_412_and_creates_none()
 {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;

    let response = invite_if_match(
        &api,
        &ada,
        &workspace,
        "carol@example.com",
        "admin",
        "\"1\"",
    )
    .await;

    assert_eq!(response.status, 412);
    assert_eq!(response.json()["code"], "request.precondition_failed");
    assert_eq!(written(&api).await, "0 0 0 0");
}

#[tokio::test]
async fn invitations_018_an_if_match_of_a_star_alone_invites_as_none_does() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;

    let response = invite_if_match(&api, &ada, &workspace, "carol@example.com", "admin", "*").await;

    assert_eq!(response.status, 201);
    assert_eq!(response.header("etag"), "\"1\"");
}

#[tokio::test]
async fn invitations_018_a_member_s_address_answers_409_whatever_its_if_match() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let bob = users::register(&api, "bob@example.com").await;
    let workspace = acme(&api, &ada, &[(&bob, "member")]).await;

    let response =
        invite_if_match(&api, &ada, &workspace, "bob@example.com", "admin", "\"1\"").await;

    assert_eq!(response.status, 409);
    assert_eq!(response.json()["code"], "invitations.already_member");
    assert_eq!(written(&api).await, "0 0 0 0");
}

#[tokio::test]
async fn invitations_018_an_invitation_at_a_role_the_caller_may_not_offer_answers_403_whatever_its_if_match()
 {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let bob = users::register(&api, "bob@example.com").await;
    let workspace = acme(&api, &ada, &[(&bob, "admin")]).await;
    invite(&api, &ada, &workspace, "carol@example.com", "admin").await;

    let response = invite_if_match(
        &api,
        &bob,
        &workspace,
        "carol@example.com",
        "member",
        "\"9\"",
    )
    .await;

    assert_eq!(response.status, 403);
    assert_eq!(response.json()["code"], "request.permission_denied");
    let row = api
        .database()
        .owner_reads("SELECT role::text || ' ' || version FROM invitations")
        .await;
    assert_eq!(row, ["admin 1"]);
}

#[tokio::test]
async fn invitations_018_a_keyed_retry_answers_the_first_answer_whatever_its_if_match_names() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let workspace = acme(&api, &ada, &[]).await;
    let read = invite(&api, &ada, &workspace, "carol@example.com", "member").await;
    let path = format!("/v1/workspaces/{workspace}/invitations");
    let body = json!({ "email": "carol@example.com", "role": "admin" });
    // A keyed refresh that names the version the client read, which the first one moves past.
    let refresh = || {
        api.post(&path, &body)
            .bearer(&ada.access)
            .header("idempotency-key", "\"refresh-carol\"")
            .header("if-match", read.header("etag"))
            .send()
    };
    let first = refresh().await;
    let before = written(&api).await;

    let retry = refresh().await;

    assert_eq!(read.header("etag"), "\"1\"");
    assert_eq!(first.status, 200);
    assert_eq!(first.header("etag"), "\"2\"");
    assert_eq!(retry.status, 200);
    assert_eq!(retry.json(), first.json());
    assert_eq!(retry.header("etag"), first.header("etag"));
    let version = api
        .database()
        .owner_reads("SELECT version::text FROM invitations")
        .await;
    assert_eq!(version, ["2"]);
    assert_eq!(written(&api).await, before);
}
