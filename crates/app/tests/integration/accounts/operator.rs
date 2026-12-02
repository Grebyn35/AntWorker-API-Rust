//! The operator's deletion of the account that holds an address (the accounts spec's "The
//! operator's deletion", ACCOUNTS-039 to ACCOUNTS-041, ADR-0271).

use std::process::Output;

use crate::support::{
    Api,
    api::one,
    execute_on, mailbox,
    operator::{self, EMAIL_OFF, SENDS_EMAIL, finished, logged, printed},
    query_waits_on_a_lock,
    users::{self, SignedIn},
    workspaces,
};

/// The subcommand's name, which its log names as its area.
const AREA: &str = "delete-account";

/// Runs the binary's `delete-account` with `arguments` on `api`'s database, in a deployment with
/// the settings `env`.
async fn run(api: &Api, env: &[(&str, &str)], arguments: &[&str]) -> Output {
    operator::run(api, AREA, env, arguments).await
}

/// Ada, who owns two workspaces whose only member she is and is a member of three of Bob's, and
/// Bob, beside her: two numbers that differ, so that each count shows which it counts.
struct Arranged {
    ada: SignedIn,
    bob: SignedIn,
    sole: [String; 2],
    shared: [String; 3],
}

/// Registers Ada at `address`, named Augusta King, a name that no other user holds, and Bob at
/// `bob`, with their workspaces, as [`Arranged`] says.
async fn arranged(api: &Api, address: &str, bob: &str) -> Arranged {
    let ada = users::register(api, address).await;
    let renamed = users::rename(api, &ada, "Augusta King", None).await;
    assert_eq!(renamed.status, 200);
    let bob = users::register(api, bob).await;
    let db = api.database();
    let sole = [
        workspaces::arrange(db, "Mine", &[(&ada.user_id, "owner")]).await,
        workspaces::arrange(db, "Labs", &[(&ada.user_id, "owner")]).await,
    ];
    let shared = [
        workspaces::arrange(
            db,
            "Acme",
            &[(&bob.user_id, "owner"), (&ada.user_id, "member")],
        )
        .await,
        workspaces::arrange(
            db,
            "Globex",
            &[(&bob.user_id, "owner"), (&ada.user_id, "admin")],
        )
        .await,
        workspaces::arrange(
            db,
            "Initech",
            &[(&bob.user_id, "owner"), (&ada.user_id, "member")],
        )
        .await,
    ];
    Arranged {
        ada,
        bob,
        sole,
        shared,
    }
}

/// How many rows each table that the deletion would change holds, as one line, which a run that
/// changed nothing leaves as it was.
async fn counts(api: &Api) -> String {
    one(
        api,
        "SELECT (SELECT count(*) FROM users) || ' ' \
         || (SELECT count(*) FROM sessions) || ' ' \
         || (SELECT count(*) FROM workspaces) || ' ' \
         || (SELECT count(*) FROM workspace_memberships) || ' ' \
         || (SELECT count(*) FROM audit_entries) || ' ' \
         || (SELECT count(*) FROM jobs)",
    )
    .await
}

/// The lines of what `output` showed the operator on its standard output, each of those that
/// ACCOUNTS-040 gives, in their order.
fn shown(output: &Output) -> Vec<String> {
    const STARTS: [&str; 6] = [
        "The account that holds the address:",
        "  user ",
        "  name ",
        "  created ",
        "Deleting it deletes ",
        "Nothing changed:",
    ];
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| STARTS.iter().any(|start| line.starts_with(start)))
        .map(str::to_owned)
        .collect()
}

#[tokio::test]
async fn accounts_039_with_confirm_the_subcommand_deletes_the_account_that_holds_the_address() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let Arranged {
        ada,
        bob,
        sole,
        shared,
    } = arranged(&api, &address, &mailbox::address("bob")).await;

    let deleted = run(&api, &SENDS_EMAIL, &[&address, "--confirm"]).await;

    finished(
        &deleted,
        AREA,
        &format!(
            "deleted the account of the user {}: workspaces whose only member was the user 2, \
             workspaces of another owner that the user left 3; its address is told",
            ada.user_id
        ),
        &[&address, "Augusta King"],
    );
    // The account went as its own deletion takes one (ACCOUNTS-013): no row names Ada.
    assert!(
        super::deletion::naming(&api, &ada.user_id).await.is_empty(),
        "{:?}",
        super::deletion::naming(&api, &ada.user_id).await
    );
    let refused = api.get("/v1/users/me").bearer(&ada.access).send().await;
    assert_eq!(refused.status, 401);
    // Both workspaces whose only member she was went with her, and the three that she shared
    // stay, each with Bob alone, and with an entry that records her leaving (ACCOUNTS-014).
    let ids = |ids: &[String]| {
        ids.iter()
            .map(|id| format!("'{id}'"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let arranged_shared = shared.clone();
    let (sole, shared) = (ids(&sole), ids(&shared));
    assert_eq!(
        one(
            &api,
            &format!(
                "SELECT (SELECT count(*) FROM workspaces WHERE id IN ({sole})) || ' ' \
                 || (SELECT count(*) FROM workspaces WHERE id IN ({shared})) || ' ' \
                 || (SELECT string_agg(DISTINCT user_id::text, ',') FROM workspace_memberships \
                     WHERE workspace_id IN ({shared})) || ' ' \
                 || (SELECT count(*) FROM audit_entries \
                     WHERE action = 'member.left' AND workspace_id IN ({shared}))"
            )
        )
        .await,
        format!("0 3 {} 3", bob.user_id)
    );
    // Each workspace that she shared publishes `member.left`, which requires `members.read`, with
    // her ID (ACCOUNTS-014).
    let mut published: Vec<String> = arranged_shared
        .iter()
        .map(|id| format!("{id} members.read {}", ada.user_id))
        .collect();
    published.sort();
    assert_eq!(
        api.database()
            .owner_reads(
                "SELECT workspace_id::text || ' ' || coalesce(permission, '-') || ' ' \
                 || (payload->>'user_id') FROM events WHERE name = 'member.left' ORDER BY 1"
            )
            .await,
        published
    );
    // Bob's account stays as it was.
    let bob_record = api.get("/v1/users/me").bearer(&bob.access).send().await;
    assert_eq!(bob_record.status, 200);
}

#[tokio::test]
async fn accounts_039_the_logged_counts_are_those_that_its_lock_of_the_memberships_finds() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let Arranged { ada, shared, .. } = arranged(&api, &address, &mailbox::address("bob")).await;
    // Another transaction removes Ada from one of the three workspaces that she shares, and holds
    // that membership's row until it commits.
    let mut removal = api
        .database()
        .holding(&format!(
            "DELETE FROM workspace_memberships WHERE workspace_id = '{}' AND user_id = '{}'",
            shared[0], ada.user_id
        ))
        .await;

    let deletion = tokio::spawn({
        let (api, address) = (api.clone(), address.clone());
        async move { run(&api, &SENDS_EMAIL, &[&address, "--confirm"]).await }
    });
    // The subcommand waits for that row at its lock of Ada's memberships, and finds it gone once
    // the removal commits: a read before the lock would have counted three.
    query_waits_on_a_lock(api.database(), "FROM workspace_memberships").await;
    execute_on(&mut removal, "COMMIT").await;
    let deleted = deletion.await.unwrap();

    finished(
        &deleted,
        AREA,
        &format!(
            "deleted the account of the user {}: workspaces whose only member was the user 2, \
             workspaces of another owner that the user left 2; its address is told",
            ada.user_id
        ),
        &[&address, "Augusta King"],
    );
}

#[tokio::test]
async fn accounts_039_with_email_off_the_log_says_that_the_address_isn_t_told() {
    let api = Api::without_email().await;
    let Arranged { ada, .. } = arranged(&api, "ada@example.com", "bob@example.com").await;

    let deleted = run(&api, &EMAIL_OFF, &["ada@example.com", "--confirm"]).await;

    finished(
        &deleted,
        AREA,
        &format!(
            "deleted the account of the user {}: workspaces whose only member was the user 2, \
             workspaces of another owner that the user left 3; email is off, so its address \
             isn't told",
            ada.user_id
        ),
        &["ada@example.com", "Augusta King"],
    );
    assert_eq!(
        one(
            &api,
            &format!(
                "SELECT (SELECT count(*) FROM users WHERE id = '{}') || ' ' \
                 || (SELECT count(*) FROM jobs WHERE kind = 'platform.send_email')",
                ada.user_id
            )
        )
        .await,
        "0 0"
    );
}

#[tokio::test]
async fn accounts_040_without_confirm_the_subcommand_shows_what_the_deletion_would_delete() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    let Arranged { ada, .. } = arranged(&api, &address, &mailbox::address("bob")).await;
    api.database()
        .owner_executes(&format!(
            "UPDATE users SET created_at = timestamptz '2026-11-01T10:00:00.5Z' WHERE id = '{}'",
            ada.user_id
        ))
        .await;
    let before = counts(&api).await;

    let output = run(&api, &SENDS_EMAIL, &[&address]).await;

    assert_eq!(output.status.code(), Some(0), "{}", printed(&output));
    assert_eq!(
        shown(&output),
        [
            "The account that holds the address:".to_owned(),
            format!("  user {}", ada.user_id),
            "  name Augusta King".to_owned(),
            "  created 2026-11-01T10:00:00.500000Z".to_owned(),
            "Deleting it deletes the workspaces whose only member is its user, 2, and the user \
             leaves the workspaces that another member owns, 3."
                .to_owned(),
            "Nothing changed: run it again with --confirm to delete the account.".to_owned(),
        ],
        "{}",
        printed(&output)
    );
    // The log says what it showed, by the user's ID, and holds neither the name nor the address
    // (OBS-04).
    let logged = logged(&output);
    assert!(logged.contains(AREA), "{logged}");
    assert!(
        logged.contains(&format!(
            "showed what deleting the account of the user {} would delete: workspaces whose only \
             member is the user 2, workspaces of another owner that the user leaves 3; nothing \
             changed",
            ada.user_id
        )),
        "{logged}"
    );
    for absent in [address.as_str(), "Augusta King"] {
        assert!(!logged.contains(absent), "{absent}: {logged}");
    }
    assert_eq!(counts(&api).await, before);
    let record = api.get("/v1/users/me").bearer(&ada.access).send().await;
    assert_eq!(record.status, 200);
}

#[tokio::test]
async fn ops_03_what_delete_account_shows_its_operator_is_printed_outside_the_logs() {
    let api = Api::without_email().await;
    let ada = users::register(&api, "ada@example.com").await;
    let renamed = users::rename(&api, &ada, "Augusta King", None).await;
    assert_eq!(renamed.status, 200);
    let settings: Vec<(&str, &str)> = EMAIL_OFF
        .into_iter()
        .chain([("ENVIRONMENT", "production")])
        .collect();

    let output = run(&api, &settings, &["ada@example.com"]).await;

    assert_eq!(output.status.code(), Some(0), "{}", printed(&output));
    // Production logs JSON lines (OBS-01): what the subcommand shows is no line of them, and no
    // log line holds what it shows.
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let (logs, lines): (Vec<&str>, Vec<&str>) = stdout
        .lines()
        .partition(|line| serde_json::from_str::<serde_json::Value>(line).is_ok());
    assert_eq!(lines.len(), 6, "{stdout}");
    assert_eq!(lines[2], "  name Augusta King", "{stdout}");
    let finished: Vec<serde_json::Value> = logs
        .iter()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .filter(|line| line["message"] == "subcommand finished")
        .collect();
    assert_eq!(finished.len(), 1, "{stdout}");
    assert_eq!(finished[0]["startup.area"], AREA);
    for absent in ["Augusta King", "ada@example.com"] {
        assert!(
            logs.iter().all(|line| !line.contains(absent)),
            "{absent}: {stdout}"
        );
    }
}

#[tokio::test]
async fn accounts_041_an_address_that_no_account_holds_or_that_isn_t_one_changes_nothing() {
    let api = Api::new().await;
    users::register(&api, "bob@example.com").await;
    let before = counts(&api).await;

    for confirm in [&[][..], &["--confirm"][..]] {
        for (given, message) in [
            (
                "nobody@example.com",
                "no account holds the address: nothing changed",
            ),
            (
                "nobody-at-example.com",
                "the address given isn't an email address, so no account holds it: nothing \
                 changed",
            ),
        ] {
            let arguments: Vec<&str> = std::iter::once(given)
                .chain(confirm.iter().copied())
                .collect();

            let output = run(&api, &SENDS_EMAIL, &arguments).await;

            operator::refused(&output, AREA, message, &[given]);
            assert!(shown(&output).is_empty(), "{}", printed(&output));
            assert!(refusal_shown(&output).is_empty(), "{}", printed(&output));
        }
    }
    assert_eq!(counts(&api).await, before);
}

/// Ada, who owns five workspaces with another member, created in the reverse of their names'
/// order, so that few orders but their IDs' would match theirs by chance, one whose only member
/// she is, and is a member of one that Bob owns, and Bob, who owns one with Carol that Ada isn't a
/// member of.
struct Owning {
    /// The five that Ada owns with another member, in the order of their IDs.
    shared: Vec<String>,
    /// Each other workspace, which no refusal shows.
    others: [String; 3],
}

/// Registers Ada, Bob and Carol, with their workspaces, as [`Owning`] says.
async fn owning(api: &Api) -> Owning {
    let ada = users::register(api, "ada@example.com").await;
    let bob = users::register(api, "bob@example.com").await;
    let carol = users::register(api, "carol@example.com").await;
    let db = api.database();
    let mut shared = Vec::new();
    for (name, role) in [
        ("Wonka", "member"),
        ("Stark", "admin"),
        ("Initech", "member"),
        ("Globex", "admin"),
        ("Acme", "member"),
    ] {
        shared.push(
            workspaces::arrange(db, name, &[(&ada.user_id, "owner"), (&bob.user_id, role)]).await,
        );
    }
    shared.sort();
    let others = [
        workspaces::arrange(db, "Mine", &[(&ada.user_id, "owner")]).await,
        workspaces::arrange(
            db,
            "Hooli",
            &[(&bob.user_id, "owner"), (&ada.user_id, "member")],
        )
        .await,
        workspaces::arrange(
            db,
            "Umbrella",
            &[(&bob.user_id, "owner"), (&carol.user_id, "member")],
        )
        .await,
    ];
    Owning { shared, others }
}

/// The line that comes before the IDs that ACCOUNTS-041 has a refusal show.
const HEADER: &str = "The workspaces that the account's user owns with another member:";

/// The lines that ACCOUNTS-041 has the refusal of `workspaces` show, in their order.
fn refusal_lines(workspaces: &[String]) -> Vec<String> {
    std::iter::once(HEADER.to_owned())
        .chain(workspaces.iter().map(|id| format!("  workspace {id}")))
        .collect()
}

/// The lines of what `output` showed the operator on its standard output that are such a
/// refusal's, by how [`refusal_lines`] starts each, which a refusal for another reason shows none
/// of.
fn refusal_shown(output: &Output) -> Vec<String> {
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| line.starts_with(HEADER) || line.starts_with("  workspace "))
        .map(str::to_owned)
        .collect()
}

#[tokio::test]
async fn accounts_041_a_user_who_owns_workspaces_with_another_member_keeps_the_account() {
    let api = Api::new().await;
    let Owning { shared, others } = owning(&api).await;
    let before = counts(&api).await;

    for confirm in [&[][..], &["--confirm"][..]] {
        let arguments: Vec<&str> = std::iter::once("ada@example.com")
            .chain(confirm.iter().copied())
            .collect();

        let output = run(&api, &SENDS_EMAIL, &arguments).await;

        operator::refused(
            &output,
            AREA,
            "the account's user owns workspaces that have another member, 5 of them, and the \
             account is deleted only once each has another owner, or no other member: nothing \
             changed",
            &["ada@example.com"],
        );
        assert!(shown(&output).is_empty(), "{}", printed(&output));
        // On the standard output, the five that she owns with another member, and none of the
        // others, each on a line of its own, which holds nothing else, so no log line there holds
        // one; and nothing on stderr names one.
        let stdout = String::from_utf8_lossy(&output.stdout);
        let naming: Vec<&str> = stdout
            .lines()
            .filter(|line| {
                line.starts_with(HEADER) || shared.iter().chain(&others).any(|id| line.contains(id))
            })
            .collect();
        assert_eq!(naming, refusal_lines(&shared), "{}", printed(&output));
        let stderr = String::from_utf8_lossy(&output.stderr);
        for id in shared.iter().chain(&others) {
            assert!(!stderr.contains(id.as_str()), "{id}: {}", printed(&output));
        }
    }
    assert_eq!(counts(&api).await, before);
}

#[tokio::test]
async fn ops_03_what_delete_account_s_refusal_shows_its_operator_is_printed_outside_the_logs() {
    let api = Api::without_email().await;
    let Owning { shared, .. } = owning(&api).await;
    let settings: Vec<(&str, &str)> = EMAIL_OFF
        .into_iter()
        .chain([("ENVIRONMENT", "production")])
        .collect();

    let output = run(&api, &settings, &["ada@example.com"]).await;

    assert_eq!(output.status.code(), Some(1), "{}", printed(&output));
    // Production logs JSON lines (OBS-01): what the refusal shows is no line of them, and no log
    // line holds what it shows.
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let (logs, lines): (Vec<&str>, Vec<&str>) = stdout
        .lines()
        .partition(|line| serde_json::from_str::<serde_json::Value>(line).is_ok());
    assert_eq!(lines, refusal_lines(&shared), "{stdout}");
    let failed: Vec<serde_json::Value> = logs
        .iter()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .filter(|line| line["message"] == "startup failed")
        .collect();
    assert_eq!(failed.len(), 1, "{stdout}");
    assert_eq!(failed[0]["startup.area"], AREA);
    for id in &shared {
        assert!(
            logs.iter().all(|line| !line.contains(id.as_str())),
            "{id}: {stdout}"
        );
    }
}

#[tokio::test]
async fn accounts_041_with_confirm_a_deletion_that_a_held_row_interrupts_changes_nothing() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let db = api.database();
    // Another request holds an entry of Ada's own log, which deleting her row deletes.
    let mut held = db
        .holding(&format!(
            "SELECT 1 FROM audit_entries WHERE user_id = '{}' FOR UPDATE",
            ada.user_id
        ))
        .await;
    let before = counts(&api).await;

    // Showing what the deletion would delete deletes nothing, so the held row doesn't stop it.
    let output = run(&api, &SENDS_EMAIL, &["ada@example.com"]).await;
    assert_eq!(output.status.code(), Some(0), "{}", printed(&output));
    // The lock is held until the subcommand has ended, so a deletion that waited for it would
    // never end.
    let interrupted = run(&api, &SENDS_EMAIL, &["ada@example.com", "--confirm"]).await;
    execute_on(&mut held, "ROLLBACK").await;

    operator::refused(
        &interrupted,
        AREA,
        "another transaction, such as a request of the account's user or a job, held what the \
         deletion deletes, or a request of the user's added a membership while it ran: nothing \
         changed; run it again",
        &["ada@example.com"],
    );
    assert!(shown(&interrupted).is_empty(), "{}", printed(&interrupted));
    assert!(
        refusal_shown(&interrupted).is_empty(),
        "{}",
        printed(&interrupted)
    );
    assert_eq!(counts(&api).await, before);
}

#[tokio::test]
async fn accounts_041_with_confirm_the_ids_are_those_that_the_deletion_s_own_read_finds() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let bob = users::register(&api, "bob@example.com").await;
    let db = api.database();
    workspaces::arrange(db, "Mine", &[(&ada.user_id, "owner")]).await;
    let acme = one(&api, "SELECT uuidv7()::text").await;
    // Another transaction holds Ada's membership of Mine, and creates Acme, which she owns with
    // Bob as a member.
    let mut creation = db
        .holding(&format!(
            "SELECT 1 FROM workspace_memberships WHERE user_id = '{}' FOR UPDATE",
            ada.user_id
        ))
        .await;
    execute_on(
        &mut creation,
        &format!("INSERT INTO workspaces (id, name) VALUES ('{acme}', 'Acme')"),
    )
    .await;
    execute_on(
        &mut creation,
        &format!(
            "INSERT INTO workspace_memberships (workspace_id, user_id, role) \
             VALUES ('{acme}', '{}', 'owner'), ('{acme}', '{}', 'member')",
            ada.user_id, bob.user_id
        ),
    )
    .await;

    let deletion = tokio::spawn({
        let api = api.clone();
        async move { run(&api, &SENDS_EMAIL, &["ada@example.com", "--confirm"]).await }
    });
    // The step's lock of Ada's memberships waits at Mine's, and its read, whose snapshot came
    // before the creation commits, finds Mine alone; the deletion's own read finds Acme.
    query_waits_on_a_lock(db, "FROM workspace_memberships").await;
    execute_on(&mut creation, "COMMIT").await;
    let refused = deletion.await.unwrap();

    operator::refused(
        &refused,
        AREA,
        "the account's user owns workspaces that have another member, 1 of them, and the account \
         is deleted only once each has another owner, or no other member: nothing changed",
        &["ada@example.com"],
    );
    assert_eq!(
        refusal_shown(&refused),
        refusal_lines(&[acme]),
        "{}",
        printed(&refused)
    );
    let record = api.get("/v1/users/me").bearer(&ada.access).send().await;
    assert_eq!(record.status, 200);
}

#[tokio::test]
async fn accounts_015_the_operator_s_deletion_tells_the_address_that_the_operator_deleted_it() {
    let api = Api::new().await;
    let address = mailbox::address("ada");
    users::register(&api, &address).await;

    let deleted = run(&api, &SENDS_EMAIL, &[&address, "--confirm"]).await;
    let job = one(
        &api,
        "SELECT coalesce(user_id::text, '-') || ' ' || coalesce(workspace_id::text, '-') \
         FROM jobs WHERE kind = 'platform.send_email'",
    )
    .await;
    api.run_jobs().await;

    assert_eq!(deleted.status.code(), Some(0), "{}", printed(&deleted));
    // A job for no one: the user it would name is gone.
    assert_eq!(job, "- -");
    let emails = mailbox::to(&address).await;
    assert_eq!(emails.len(), 1);
    assert_eq!(emails[0].subject, "Your AntWorker account is deleted");
    let text = &emails[0].text;
    assert!(
        text.contains(&format!(
            "AntWorker's operator deleted your AntWorker account for {address}"
        )),
        "{text}"
    );
    assert!(
        text.contains("If you didn't ask for it, tell AntWorker's operator."),
        "{text}"
    );
    assert!(!text.contains("as you asked"), "{text}");
}
