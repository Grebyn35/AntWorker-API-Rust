//! Background jobs (the platform spec's Jobs): enqueueing, the dispatcher, the scheduler and the
//! sweeps, with probe jobs whose runs the tests steer, on a test clock.

use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use opentelemetry_proto::tonic::metrics::v1::{metric, number_data_point};
use platform::{
    authn::{Erasure, Principal},
    clock::{SharedClock, TestClock},
    db::Database,
    errors::Internal,
    jobs::{self, Job, JobContext, JobFailure, JobScope, Jobs},
    rate_limit::Checked,
    telemetry::{
        Service, names,
        testing::{
            self,
            collector::{Collector, Received, attribute},
            spans::EndedSpans,
        },
    },
    types::{SessionId, UserId},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::{
    sync::{Semaphore, mpsc, watch},
    task::JoinHandle,
};
use tracing::instrument::WithSubscriber;

use crate::support::{self, Api, Options, TestDatabase, hex, mailbox, users};

/// How long a shutdown lets runs go on, in these tests.
const GRACE: Duration = Duration::from_secs(5);

/// How long the dispatcher and the scheduler wait for their releases after the deadline
/// (PLATFORM-018).
const RELEASES: Duration = Duration::from_secs(2);

/// The dispatcher's poll, the scheduler's tick, and a lease's renewal (the platform spec's
/// Jobs).
const POLL: Duration = Duration::from_secs(1);
const TICK: Duration = Duration::from_secs(10);
const RENEWAL: Duration = Duration::from_secs(20);

/// How often a replica records how long jobs wait (PLATFORM-112).
const DELAY_EVERY: Duration = Duration::from_secs(15);

/// A job whose runs a test steers.
#[derive(Serialize, Deserialize)]
struct Probe {
    label: String,
}

impl Job for Probe {
    const KIND: &'static str = "tests.probe";
    const MOST_ATTEMPTS: u32 = 3;
    const TIME_LIMIT: Duration = Duration::from_secs(600);
}

/// A job whose runs never end on their own, so its time limit ends them.
#[derive(Serialize, Deserialize)]
struct Hanging;

impl Job for Hanging {
    const KIND: &'static str = "tests.hanging";
    const TIME_LIMIT: Duration = Duration::from_secs(30);
}

/// What a probe's run does.
#[derive(Clone, Copy, Debug)]
enum Act {
    Succeed,
    Fail,
    FailForGood,
    /// Waits until the test releases it, then succeeds.
    Wait,
    /// Waits until the test releases it, then fails.
    WaitThenFail,
    /// Waits until the test releases it, then fails for good.
    WaitThenFailForGood,
}

/// The test's side of a registry's probes: what each run does, in order, then succeeds; what
/// each run saw; and the label of each run that started.
struct Steering {
    acts: Mutex<VecDeque<Act>>,
    contexts: Mutex<Vec<JobContext>>,
    started: mpsc::UnboundedSender<String>,
    release: Semaphore,
}

impl Steering {
    fn new(acts: &[Act]) -> (Arc<Self>, mpsc::UnboundedReceiver<String>) {
        let (started, starts) = mpsc::unbounded_channel();
        let steering = Arc::new(Self {
            acts: Mutex::new(acts.iter().copied().collect()),
            contexts: Mutex::new(Vec::new()),
            started,
            release: Semaphore::new(0),
        });
        (steering, starts)
    }

    async fn run(&self, context: JobContext, label: String) -> Result<(), JobFailure> {
        let act = self
            .acts
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or(Act::Succeed);
        self.contexts.lock().unwrap().push(context);
        self.started.send(label).unwrap();
        if matches!(
            act,
            Act::Wait | Act::WaitThenFail | Act::WaitThenFailForGood
        ) {
            self.release.acquire().await.unwrap().forget();
        }
        match act {
            Act::Succeed | Act::Wait => Ok(()),
            Act::Fail | Act::WaitThenFail => {
                Err(JobFailure::Transient(Internal::new("the probe failed")))
            }
            Act::FailForGood | Act::WaitThenFailForGood => Err(JobFailure::Permanent(
                Internal::new("the probe failed for good"),
            )),
        }
    }
}

/// A registry whose probes `steering` steers, beside `platform`'s sweeps, and whose hanging
/// jobs never end.
fn registry(database: &Database, steering: &Arc<Steering>) -> Jobs {
    let mut jobs = Jobs::new(database, Duration::from_secs(14 * 86_400));
    let probes = steering.clone();
    jobs.queued(move |context, probe: Probe| {
        let steering = probes.clone();
        async move { steering.run(context, probe.label).await }
    })
    .unwrap();
    jobs.queued(|_, Hanging| std::future::pending()).unwrap();
    jobs
}

/// Enqueues `job` for `scope` in a unit of work of its own, which commits.
async fn enqueue<J: Job>(database: &Database, scope: JobScope, job: &J) {
    let mut uow = database.begin(&support::client(), None).await.unwrap();
    uow.enqueue(scope, job).await.unwrap();
    uow.commit().await.unwrap();
}

fn probe(label: &str) -> Probe {
    Probe {
        label: label.to_owned(),
    }
}

/// `jobs` running on `database` with `clock`, as `serve` runs them, until the sender stops them.
fn start(
    jobs: Jobs,
    database: &Database,
    clock: &Arc<TestClock>,
) -> (watch::Sender<bool>, JoinHandle<()>) {
    let (stop, stopping) = watch::channel(false);
    let clock: SharedClock = clock.clone();
    let running = tokio::spawn(jobs.run(database.clone(), clock, stopping, GRACE));
    (stop, running)
}

#[tokio::test]
async fn platform_012_a_job_exists_only_if_its_unit_of_work_commits() {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let mut rolled_back = database.begin(&support::client(), None).await.unwrap();
    rolled_back
        .enqueue(JobScope::for_tests(), &probe("rolled back"))
        .await
        .unwrap();

    drop(rolled_back);
    enqueue(&database, JobScope::for_tests(), &probe("committed")).await;

    let jobs = db
        .owner_reads(
            "SELECT kind || ' ' || (payload->>'label') || ' ' || state::text || ' ' || attempts \
             FROM jobs",
        )
        .await;
    assert_eq!(jobs, ["tests.probe committed waiting 0"]);
}

/// A job whose run would send an email, which `queued_email` registers (PLATFORM-114).
#[derive(Serialize, Deserialize)]
struct Mailing {
    label: String,
}

impl Job<Checked> for Mailing {
    const KIND: &'static str = "tests.mailing";
}

/// A second payload type of [`Mailing`]'s kind, which implements `Job`, and whose payload doesn't
/// read as a `Mailing`.
#[derive(Serialize, Deserialize)]
struct Impostor {
    name: String,
}

impl Job for Impostor {
    const KIND: &'static str = "tests.mailing";
}

/// A payload type of [`Mailing`]'s kind that implements both `Job` and `Job<Checked>`.
#[derive(Serialize, Deserialize)]
struct Both {
    label: String,
}

impl<P> Job<P> for Both {
    const KIND: &'static str = "tests.mailing";
}

fn impostor(name: &str) -> Impostor {
    Impostor {
        name: name.to_owned(),
    }
}

#[tokio::test]
async fn platform_114_a_job_of_a_kind_that_queued_email_registered_runs_only_if_its_enqueue_took_the_proof()
 {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let ran = Arc::new(Mutex::new(Vec::new()));
    // A probe's kind, which `Jobs::queued` registers, beside a mailing's.
    let (steering, mut starts) = Steering::new(&[]);
    let mut jobs = registry(&database, &steering);
    let runs = ran.clone();
    jobs.queued_email(move |_, mailing: Mailing, _| {
        runs.lock().unwrap().push(mailing.label);
        async { Ok(()) }
    })
    .unwrap();
    let mut uow = database.begin(&support::client(), None).await.unwrap();
    uow.enqueue(JobScope::for_tests(), &impostor("impostor"))
        .await
        .unwrap();
    let both = Both {
        label: "both".to_owned(),
    };
    uow.enqueue(JobScope::for_tests(), &both).await.unwrap();
    uow.enqueue(JobScope::for_tests(), &probe("probe"))
        .await
        .unwrap();
    uow.enqueue_email(
        JobScope::for_tests(),
        &Mailing {
            label: "mailing".to_owned(),
        },
        &Checked::for_tests(),
    )
    .await
    .unwrap();
    uow.commit().await.unwrap();
    // A unit of work of another database, on which no registry is built, as an operator's
    // subcommand opens one.
    let other = db.app().await;
    enqueue(&other, JobScope::for_tests(), &impostor("another database")).await;
    // A row whose insert names no `may_send`.
    db.owner_executes(
        "INSERT INTO jobs (kind, payload) VALUES ('tests.mailing', '{\"label\": \"previous release\"}')",
    )
    .await;
    let recorded = db
        .owner_reads(
            "SELECT coalesce(payload->>'label', payload->>'name') || ' ' || may_send::text \
             FROM jobs ORDER BY 1",
        )
        .await;

    let clock: SharedClock = Arc::new(TestClock::default());
    let runs = jobs.run_pending(&database, &clock).await;

    assert_eq!(
        recorded,
        [
            "another database false",
            "both false",
            "impostor false",
            "mailing true",
            "previous release true",
            "probe false",
        ]
    );
    assert_eq!(runs, 6);
    assert_eq!(starts.try_recv().unwrap(), "probe");
    let mut ran = ran.lock().unwrap().clone();
    ran.sort();
    assert_eq!(ran, ["mailing", "previous release"]);
    let left = db
        .owner_reads(
            "SELECT coalesce(payload->>'label', payload->>'name') || ' ' || state::text || ' ' \
             || attempts || ' ' || failure FROM jobs ORDER BY 1",
        )
        .await;
    let failure = "internal error: the job's enqueue took no proof that its email may be sent: a job \
                   whose run sends an email is enqueued through enqueue_email";
    assert_eq!(
        left,
        [
            format!("another database dead 1 {failure}"),
            format!("both dead 1 {failure}"),
            format!("impostor dead 1 {failure}"),
        ]
    );
}

#[tokio::test]
async fn platform_013_a_job_runs_with_the_scope_of_the_proof_that_enqueued_it() {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (steering, _starts) = Steering::new(&[]);
    let jobs = registry(&database, &steering);
    let user = UserId::from_uuid(uuid::Uuid::from_u128(7));
    #[expect(
        clippy::disallowed_methods,
        reason = "the test proves the scope that a principal gives a job"
    )]
    let principal = Principal::new(user, SessionId::from_uuid(uuid::Uuid::from_u128(8)));
    enqueue(&database, principal.job_scope(), &probe("mine")).await;
    let id = db.owner_reads("SELECT id::text FROM jobs").await;

    let clock: SharedClock = Arc::new(TestClock::default());
    jobs.run_pending(&database, &clock).await;

    let contexts = steering.contexts.lock().unwrap();
    assert_eq!(contexts.len(), 1);
    assert_eq!(contexts[0].scope().user(), Some(user));
    assert_eq!(contexts[0].scope().workspace(), None);
    assert_eq!(contexts[0].attempt(), 1);
    assert_eq!(id, [contexts[0].id().to_string()]);
}

#[tokio::test]
async fn platform_013_a_job_that_an_account_s_deletion_enqueues_once_it_is_erased_runs_for_no_one()
{
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (steering, _starts) = Steering::new(&[]);
    let jobs = registry(&database, &steering);
    #[expect(
        clippy::disallowed_methods,
        reason = "the test builds the principal whose own deletion's erasure gives a job its scope"
    )]
    let principal = Principal::new(
        UserId::from_uuid(uuid::Uuid::from_u128(7)),
        SessionId::from_uuid(uuid::Uuid::from_u128(8)),
    );
    #[expect(
        clippy::disallowed_methods,
        reason = "the test proves the scope of a job that the operator's deletion enqueues"
    )]
    let operators = Erasure::operator(UserId::from_uuid(uuid::Uuid::from_u128(9)));
    // The user's own deletion and the operator's (ACCOUNTS-039).
    for erasure in [Erasure::own(&principal, &Checked::for_tests()), operators] {
        #[expect(
            clippy::disallowed_methods,
            reason = "the test proves the scope of a job that an account's deletion enqueues"
        )]
        let scope = erasure.erased_job_scope();
        enqueue(&database, scope, &probe("farewell")).await;
    }

    let clock: SharedClock = Arc::new(TestClock::default());
    jobs.run_pending(&database, &clock).await;

    let contexts = steering.contexts.lock().unwrap();
    assert_eq!(contexts.len(), 2);
    for context in contexts.iter() {
        assert_eq!(context.scope().user(), None);
        assert_eq!(context.scope().workspace(), None);
    }
}

#[tokio::test]
async fn platform_013_a_job_that_an_unauthenticated_request_enqueues_runs_for_the_account_it_named_or_no_one()
 {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (steering, _starts) = Steering::new(&[]);
    let jobs = registry(&database, &steering);
    let user = UserId::from_uuid(uuid::Uuid::from_u128(7));
    #[expect(
        clippy::disallowed_methods,
        reason = "the test proves the scope of a job that a reset enqueues for the account it names"
    )]
    let named = JobScope::attempt(Some(user));
    #[expect(
        clippy::disallowed_methods,
        reason = "the test proves the scope of a job that a reset enqueues for no account"
    )]
    let nobody = JobScope::attempt(None);
    enqueue(&database, named, &probe("named")).await;
    enqueue(&database, nobody, &probe("nobody")).await;

    let clock: SharedClock = Arc::new(TestClock::default());
    jobs.run_pending(&database, &clock).await;

    let contexts = steering.contexts.lock().unwrap();
    let scopes: Vec<(Option<UserId>, Option<platform::types::WorkspaceId>)> = contexts
        .iter()
        .map(|context| (context.scope().user(), context.scope().workspace()))
        .collect();
    assert_eq!(scopes.len(), 2);
    assert!(scopes.contains(&(Some(user), None)));
    assert!(scopes.contains(&(None, None)));
}

#[tokio::test]
async fn platform_014_a_failing_job_retries_with_backoff_then_moves_to_the_dead_letter_state() {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (steering, _starts) = Steering::new(&[Act::Fail, Act::Fail, Act::Fail]);
    let jobs = registry(&database, &steering);
    let clock: SharedClock = Arc::new(TestClock::default());
    enqueue(&database, JobScope::for_tests(), &probe("flaky")).await;
    let state = "SELECT state::text || ' ' || attempts || ' ' || coalesce(failure, '-') || ' ' \
                 || (claim_id IS NULL)::text || ' ' || coalesce(payload->>'label', '-') FROM jobs";

    jobs.run_pending(&database, &clock).await;
    let first = db.owner_reads(state).await;
    let first_wait = db
        .owner_reads(
            "SELECT (run_at > now() + interval '4 seconds' \
             AND run_at <= now() + interval '10 seconds')::text FROM jobs",
        )
        .await;
    db.owner_executes("UPDATE jobs SET run_at = now()").await;
    jobs.run_pending(&database, &clock).await;
    let second_wait = db
        .owner_reads(
            "SELECT (run_at > now() + interval '9 seconds' \
             AND run_at <= now() + interval '20 seconds')::text FROM jobs",
        )
        .await;
    db.owner_executes("UPDATE jobs SET run_at = now()").await;
    jobs.run_pending(&database, &clock).await;

    assert_eq!(
        first,
        ["waiting 1 internal error: the probe failed true flaky"]
    );
    assert_eq!(first_wait, ["true"]);
    assert_eq!(second_wait, ["true"]);
    let dead = db.owner_reads(state).await;
    assert_eq!(dead, ["dead 3 internal error: the probe failed true flaky"]);
    let dead_at = db
        .owner_reads("SELECT (dead_at IS NOT NULL)::text FROM jobs")
        .await;
    assert_eq!(dead_at, ["true"]);
}

#[tokio::test]
async fn platform_014_a_permanent_failure_moves_the_job_to_the_dead_letter_state_at_once() {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (steering, _starts) = Steering::new(&[Act::FailForGood]);
    let jobs = registry(&database, &steering);
    enqueue(&database, JobScope::for_tests(), &probe("doomed")).await;

    let clock: SharedClock = Arc::new(TestClock::default());
    jobs.run_pending(&database, &clock).await;

    let jobs = db
        .owner_reads("SELECT state::text || ' ' || attempts || ' ' || failure FROM jobs")
        .await;
    assert_eq!(jobs, ["dead 1 internal error: the probe failed for good"]);
}

#[tokio::test]
async fn platform_014_a_payload_that_doesn_t_read_as_its_kind_moves_the_job_to_the_dead_letter_state_at_once()
 {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (steering, mut starts) = Steering::new(&[]);
    let jobs = registry(&database, &steering);
    db.owner_executes(
        "INSERT INTO jobs (kind, payload) VALUES ('tests.probe', '{\"name\": \"x\"}')",
    )
    .await;

    let clock: SharedClock = Arc::new(TestClock::default());
    jobs.run_pending(&database, &clock).await;

    let jobs = db
        .owner_reads("SELECT state::text || ' ' || attempts || ' ' || failure FROM jobs")
        .await;
    assert_eq!(
        jobs,
        ["dead 1 internal error: the payload doesn't read as its kind"]
    );
    assert!(starts.try_recv().is_err(), "the probe's handler ran");
}

#[tokio::test]
async fn platform_014_a_succeeded_job_keeps_no_row() {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (steering, _starts) = Steering::new(&[Act::Succeed]);
    let jobs = registry(&database, &steering);
    enqueue(&database, JobScope::for_tests(), &probe("done")).await;

    let clock: SharedClock = Arc::new(TestClock::default());
    let runs = jobs.run_pending(&database, &clock).await;

    assert_eq!(runs, 1);
    let left = db.owner_reads("SELECT count(*)::text FROM jobs").await;
    assert_eq!(left, ["0"]);
}

/// A registry with the periodic job `tests.periodic`, every hour, whose runs count themselves,
/// say they started, and wait until the test releases them.
fn periodic_registry(
    database: &Database,
    runs: &Arc<AtomicU32>,
    started: &mpsc::UnboundedSender<()>,
    release: &Arc<Semaphore>,
) -> Jobs {
    let mut jobs = Jobs::new(database, Duration::from_secs(86_400));
    let (runs, started, release) = (runs.clone(), started.clone(), release.clone());
    jobs.periodic(
        "tests.periodic",
        Duration::from_secs(3_600),
        Duration::from_secs(3_600),
        move |_| {
            let (runs, started, release) = (runs.clone(), started.clone(), release.clone());
            async move {
                runs.fetch_add(1, Ordering::SeqCst);
                started.send(()).unwrap();
                release.acquire().await.unwrap().forget();
                Ok(())
            }
        },
    )
    .unwrap();
    jobs
}

#[tokio::test]
async fn platform_015_a_periodic_job_runs_once_per_interval_across_replicas_and_a_long_run_keeps_its_lease()
 {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let runs = Arc::new(AtomicU32::new(0));
    let (started, mut starts) = mpsc::unbounded_channel();
    let release = Arc::new(Semaphore::new(0));
    let (clock_a, clock_b) = (
        Arc::new(TestClock::default()),
        Arc::new(TestClock::default()),
    );
    let (stop_a, a) = start(
        periodic_registry(&database, &runs, &started, &release),
        &database,
        &clock_a,
    );
    starts.recv().await.unwrap();
    let lease = "SELECT lease_expires_at::text FROM job_schedules WHERE name = 'tests.periodic'";
    let first_lease = db.owner_reads(lease).await.remove(0);

    // A second replica looks while the first one's run holds the lease.
    let (stop_b, b) = start(
        periodic_registry(&database, &runs, &started, &release),
        &database,
        &clock_b,
    );
    clock_b.sleeping(TICK).await;
    // The first replica's run outlasts a renewal.
    clock_a.advance(RENEWAL);
    clock_a.sleeping(RENEWAL).await;
    let renewed = db
        .owner_reads(&format!(
            "SELECT (lease_expires_at > '{first_lease}'::timestamptz)::text FROM job_schedules \
             WHERE name = 'tests.periodic'"
        ))
        .await;
    release.add_permits(1);
    stop_a.send_replace(true);
    a.await.unwrap();
    // The second replica looks again once the run ended.
    clock_b.advance(TICK);
    clock_b.sleeping(TICK).await;
    stop_b.send_replace(true);
    b.await.unwrap();

    assert_eq!(renewed, ["true"]);
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    let next = db
        .owner_reads(
            "SELECT (next_run_at > now() + interval '59 minutes')::text || ' ' \
             || (claim_id IS NULL)::text FROM job_schedules WHERE name = 'tests.periodic'",
        )
        .await;
    assert_eq!(next, ["true true"]);
}

#[tokio::test]
async fn platform_016_a_replica_runs_at_most_4_jobs_at_once_and_claims_only_kinds_it_holds() {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (steering, mut starts) = Steering::new(&[Act::Wait; 5]);
    for label in ["1", "2", "3", "4", "5"] {
        enqueue(&database, JobScope::for_tests(), &probe(label)).await;
    }
    db.owner_executes("INSERT INTO jobs (kind, payload) VALUES ('tests.unknown', '{}')")
        .await;
    let clock = Arc::new(TestClock::default());
    let (stop, running) = start(registry(&database, &steering), &database, &clock);

    for _ in 0..4 {
        starts.recv().await.unwrap();
    }
    clock.sleeping(POLL).await;
    // A poll while the 4 runs go on claims nothing.
    clock.advance(POLL);
    clock.sleeping(POLL).await;
    let four_claimed = db
        .owner_reads("SELECT count(*)::text FROM jobs WHERE claim_id IS NOT NULL")
        .await;
    // A fifth run that started already is kept, so that the test goes on to its assertions.
    let early = starts.try_recv().ok();
    let fifth_waited = early.is_none();
    steering.release.add_permits(1);
    let fifth = match early {
        Some(label) => label,
        None => starts.recv().await.unwrap(),
    };
    // A job committed with no run in flight runs at a poll. The clock moves on only while the
    // replica sleeps its poll, and each time it does, until the job starts: a claim that read
    // the queue before the commit may return after it, and the replica then sleeps a poll from
    // there, which a clock that had moved on before would never end.
    steering.release.add_permits(4);
    let claimed = "SELECT count(*)::text FROM jobs WHERE claim_id IS NOT NULL";
    while db.owner_reads(claimed).await != ["0"] {
        tokio::task::yield_now().await;
    }
    enqueue(&database, JobScope::for_tests(), &probe("later")).await;
    let later = loop {
        tokio::select! {
            biased;
            label = starts.recv() => break label.unwrap(),
            () = clock.sleeping(POLL) => clock.advance(POLL),
        }
    };
    stop.send_replace(true);
    running.await.unwrap();

    assert_eq!(four_claimed, ["4"]);
    assert!(fifth_waited);
    assert_eq!(fifth, "5");
    assert_eq!(later, "later");
    let unknown = db
        .owner_reads("SELECT attempts::text FROM jobs WHERE kind = 'tests.unknown'")
        .await;
    assert_eq!(unknown, ["0"]);
}

#[tokio::test]
async fn platform_017_a_run_that_passes_its_time_limit_is_cancelled_and_fails() {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (steering, _starts) = Steering::new(&[]);
    enqueue(&database, JobScope::for_tests(), &Hanging).await;
    let clock = Arc::new(TestClock::default());
    let (stop, running) = start(registry(&database, &steering), &database, &clock);

    clock.sleeping(Hanging::TIME_LIMIT).await;
    clock.advance(Hanging::TIME_LIMIT);
    clock.sleeping(POLL).await;
    stop.send_replace(true);
    running.await.unwrap();

    let jobs = db
        .owner_reads(
            "SELECT state::text || ' ' || attempts || ' ' || failure || ' ' \
             || (claim_id IS NULL)::text FROM jobs",
        )
        .await;
    assert_eq!(
        jobs,
        ["waiting 1 internal error: the run passed its time limit true"]
    );
}

#[tokio::test]
async fn platform_017_a_run_that_goes_on_renews_its_job_s_lease_every_20_seconds() {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (steering, mut starts) = Steering::new(&[Act::Wait]);
    enqueue(&database, JobScope::for_tests(), &probe("long")).await;
    let clock = Arc::new(TestClock::default());
    let (stop, running) = start(registry(&database, &steering), &database, &clock);
    starts.recv().await.unwrap();
    // The sweeps, which the scheduler runs at its first tick, have ended, so the renewal that the
    // clock waits for below is the probe's.
    let swept = "SELECT count(*)::text FROM job_schedules \
                 WHERE claim_id IS NULL AND next_run_at > now()";
    while db.owner_reads(swept).await != ["4"] {
        tokio::task::yield_now().await;
    }
    let lease = db
        .owner_reads("SELECT lease_expires_at::text FROM jobs")
        .await
        .remove(0);

    clock.advance(RENEWAL);
    // The run sleeps again once it has renewed.
    clock.sleeping(RENEWAL).await;
    let renewed = db
        .owner_reads(&format!(
            "SELECT (lease_expires_at > '{lease}'::timestamptz)::text FROM jobs"
        ))
        .await;
    steering.release.add_permits(1);
    stop.send_replace(true);
    running.await.unwrap();

    assert_eq!(renewed, ["true"]);
}

#[tokio::test]
async fn platform_017_a_job_whose_lease_ran_out_runs_again_and_the_stale_run_changes_nothing() {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (stale, mut stale_starts) = Steering::new(&[Act::Wait]);
    let (fresh, _fresh_starts) = Steering::new(&[Act::Fail]);
    enqueue(&database, JobScope::for_tests(), &probe("contested")).await;
    let clock = Arc::new(TestClock::default());
    let (stop, running) = start(registry(&database, &stale), &database, &clock);
    stale_starts.recv().await.unwrap();

    // As if the first replica stopped without ending or releasing the run.
    db.owner_executes("UPDATE jobs SET lease_expires_at = now() - interval '1 second'")
        .await;
    let other: SharedClock = Arc::new(TestClock::default());
    let rerun = registry(&database, &fresh)
        .run_pending(&database, &other)
        .await;
    stale.release.add_permits(1);
    stop.send_replace(true);
    running.await.unwrap();

    assert_eq!(rerun, 1);
    let jobs = db
        .owner_reads("SELECT state::text || ' ' || attempts || ' ' || failure FROM jobs")
        .await;
    assert_eq!(jobs, ["waiting 2 internal error: the probe failed"]);
}

#[tokio::test]
async fn platform_018_at_shutdown_nothing_more_is_claimed_and_runs_still_going_are_released() {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (steering, mut starts) = Steering::new(&[Act::Wait]);
    enqueue(&database, JobScope::for_tests(), &probe("in flight")).await;
    let clock = Arc::new(TestClock::default());
    let (stop, running) = start(registry(&database, &steering), &database, &clock);
    starts.recv().await.unwrap();

    stop.send_replace(true);
    enqueue(&database, JobScope::for_tests(), &probe("too late")).await;
    clock.sleeping(GRACE).await;
    clock.advance(GRACE);
    running.await.unwrap();

    assert!(starts.try_recv().is_err());
    let jobs = db
        .owner_reads(
            "SELECT (payload->>'label') || ' ' || attempts || ' ' || (claim_id IS NULL)::text \
             FROM jobs ORDER BY created_at, id",
        )
        .await;
    assert_eq!(jobs, ["in flight 0 true", "too late 0 true"]);
}

#[tokio::test]
async fn platform_018_the_jobs_stop_within_2_seconds_of_the_deadline_while_a_release_still_waits() {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (steering, mut starts) = Steering::new(&[Act::Wait]);
    enqueue(&database, JobScope::for_tests(), &probe("in flight")).await;
    let clock = Arc::new(TestClock::default());
    let (stop, running) = start(registry(&database, &steering), &database, &clock);
    starts.recv().await.unwrap();
    let mut held = db.holding("SELECT 1 FROM jobs FOR UPDATE").await;

    stop.send_replace(true);
    clock.sleeping(GRACE).await;
    clock.advance(GRACE);
    support::query_waits_on_a_lock(&db, "UPDATE jobs SET claim_id = NULL").await;
    clock.advance(RELEASES);
    running.await.unwrap();
    let waiting = support::queries_waiting_on_locks(&db).await;
    support::execute_on(&mut held, "ROLLBACK").await;

    assert!(
        waiting
            .iter()
            .any(|query| query.contains("UPDATE jobs SET claim_id = NULL")),
        "{waiting:?}"
    );
}

#[tokio::test]
async fn platform_018_a_claim_unanswered_at_the_deadline_is_given_up() {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (steering, _starts) = Steering::new(&[]);
    // A lock that every write of `jobs` waits for, the dispatcher's claim among them, which alone
    // adds one to an attempt.
    let mut held = db.holding("LOCK TABLE jobs IN SHARE MODE").await;
    let claim = "attempts = attempts + 1";
    let clock = Arc::new(TestClock::default());
    let (stop, running) = start(registry(&database, &steering), &database, &clock);
    support::query_waits_on_a_lock(&db, claim).await;

    stop.send_replace(true);
    clock.sleeping(GRACE).await;
    clock.advance(GRACE);
    running.await.unwrap();
    let waiting = support::queries_waiting_on_locks(&db).await;
    support::execute_on(&mut held, "ROLLBACK").await;

    assert!(
        waiting.iter().any(|query| query.contains(claim)),
        "{waiting:?}"
    );
}

#[tokio::test]
async fn platform_019_each_sweep_runs_every_hour() {
    let api = Api::new().await;

    let intervals = [
        "platform.expire_rate_limit_buckets",
        "platform.expire_idempotency_records",
        "platform.expire_events",
        "platform.expire_dead_letters",
    ]
    .map(|sweep| api.interval(sweep));

    assert_eq!(intervals, [crate::support::jobs::HOUR; 4]);
}

#[tokio::test]
async fn platform_019_the_sweeps_delete_what_nothing_reads_any_more() {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (steering, _starts) = Steering::new(&[]);
    let jobs = registry(&database, &steering);
    db.owner_executes(
        "INSERT INTO rate_limit_buckets (key_hash, count, window_started_at) \
         SELECT sha256(n::text::bytea), 1, now() - interval '25 hours' \
         FROM generate_series(1, 2500) AS n",
    )
    .await;
    db.owner_executes(
        "INSERT INTO rate_limit_buckets (key_hash, count, window_started_at) \
         VALUES ('\\x01', 1, now() - interval '23 hours')",
    )
    .await;
    let user = support::users::without_password(&db, "u@example.com").await;
    db.owner_executes(&format!(
        "INSERT INTO idempotency_records (user_id, key, fingerprint, created_at) VALUES \
         ('{user}', 'old', '\\x00', now() - interval '25 hours'), \
         ('{user}', 'kept', '\\x00', now() - interval '23 hours')"
    ))
    .await;
    db.owner_executes(
        "INSERT INTO jobs (kind, payload, state, dead_at) VALUES \
         ('tests.probe', '{\"label\": \"old\"}', 'dead', now() - interval '15 days'), \
         ('tests.probe', '{\"label\": \"kept\"}', 'dead', now() - interval '13 days')",
    )
    .await;
    db.owner_executes(
        "INSERT INTO jobs (kind, payload) VALUES ('tests.probe', '{\"label\": \"waiting\"}')",
    )
    .await;

    // Each sweep runs twice, as a job may (OPS-09): the second deletes nothing more.
    for _ in 0..2 {
        for sweep in [
            "platform.expire_rate_limit_buckets",
            "platform.expire_idempotency_records",
            "platform.expire_dead_letters",
        ] {
            jobs.run_periodic(sweep).await.unwrap();
        }
    }

    let buckets = db
        .owner_reads("SELECT encode(key_hash, 'hex') FROM rate_limit_buckets")
        .await;
    assert_eq!(buckets, ["01"]);
    let records = db.owner_reads("SELECT key FROM idempotency_records").await;
    assert_eq!(records, ["kept"]);
    let left = db
        .owner_reads("SELECT payload->>'label' FROM jobs ORDER BY created_at, id")
        .await;
    assert_eq!(left, ["kept", "waiting"]);
}

#[tokio::test]
async fn platform_014_a_dead_letter_keeps_its_payload_for_the_retention_serve_reads() {
    for (retention, kept) in [(None, vec!["13 days"]), (Some(1), vec![])] {
        let mut options = Options::default();
        if let Some(days) = retention {
            options = options.set("JOB_DEAD_LETTER_RETENTION_DAYS", days);
        }
        let api = Api::with(options).await;
        let db = api.database();
        for age in ["13 days", "15 days"] {
            db.owner_executes(&format!(
                "INSERT INTO jobs (kind, payload, state, dead_at) \
                 VALUES ('tests.probe', '{{\"label\": \"{age}\"}}', 'dead', now() - interval '{age}')"
            ))
            .await;
        }

        api.run_periodic("platform.expire_dead_letters").await;

        let left = db.owner_reads("SELECT payload->>'label' FROM jobs").await;
        assert_eq!(left, kept, "with a retention of {retention:?} days");
    }
}

#[tokio::test]
async fn platform_014_the_retention_takes_1_to_365_days() {
    for days in [0, 366] {
        let refused = crate::support::api::refusal(
            &Options::default().set("JOB_DEAD_LETTER_RETENTION_DAYS", days),
        );

        assert_eq!(
            refused,
            "JOB_DEAD_LETTER_RETENTION_DAYS must be a whole number from 1 to 365"
        );
    }
}

#[tokio::test]
async fn platform_017_a_job_whose_last_attempt_s_replica_stopped_moves_to_the_dead_letter_state() {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (steering, _starts) = Steering::new(&[]);
    // A job at its last attempt, whose replica stopped during it: its lease ran out.
    db.owner_executes(&format!(
        "INSERT INTO jobs (kind, payload, attempts, claim_id, lease_expires_at) \
         VALUES ('tests.probe', '{{\"label\": \"lost\"}}', {}, gen_random_uuid(), \
         now() - interval '1 second')",
        Probe::MOST_ATTEMPTS
    ))
    .await;

    let clock: SharedClock = Arc::new(TestClock::default());
    registry(&database, &steering)
        .run_pending(&database, &clock)
        .await;

    assert!(steering.contexts.lock().unwrap().is_empty());
    let jobs = db
        .owner_reads("SELECT state::text || ' ' || attempts || ' ' || failure FROM jobs")
        .await;
    assert_eq!(
        jobs,
        ["dead 4 the replica of its last attempt stopped during it"]
    );
}

#[tokio::test]
async fn platform_018_a_run_in_flight_goes_on_after_the_signal_until_it_ends() {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (steering, mut starts) = Steering::new(&[Act::Wait]);
    enqueue(&database, JobScope::for_tests(), &probe("in flight")).await;
    let clock = Arc::new(TestClock::default());
    let (stop, running) = start(registry(&database, &steering), &database, &clock);
    starts.recv().await.unwrap();

    stop.send_replace(true);
    clock.sleeping(GRACE).await;
    steering.release.add_permits(1);
    running.await.unwrap();

    let left = db.owner_reads("SELECT count(*)::text FROM jobs").await;
    assert_eq!(left, ["0"]);
}

/// A periodic job, every hour, named `name`, whose runs say they started on `started`, then run
/// until the test releases them through `release`, or else until they are cancelled.
fn held(
    jobs: &mut Jobs,
    name: &'static str,
    started: mpsc::UnboundedSender<()>,
    release: &Arc<Semaphore>,
) {
    let release = release.clone();
    jobs.periodic(
        name,
        Duration::from_secs(3_600),
        Duration::from_secs(3_600),
        move |_| {
            let (started, release) = (started.clone(), release.clone());
            async move {
                started.send(()).unwrap();
                release.acquire().await.unwrap().forget();
                Ok(())
            }
        },
    )
    .unwrap();
}

#[tokio::test]
async fn platform_018_at_shutdown_the_scheduler_claims_nothing_more() {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let runs = Arc::new(AtomicU32::new(0));
    let (started, mut starts) = mpsc::unbounded_channel();
    let release = Arc::new(Semaphore::new(1));
    // A first replica runs `tests.periodic` once, which sets its next run an hour on.
    let (stop_first, first) = start(
        periodic_registry(&database, &runs, &started, &release),
        &database,
        &Arc::new(TestClock::default()),
    );
    starts.recv().await.unwrap();
    stop_first.send_replace(true);
    first.await.unwrap();
    // A second replica holds a run of `tests.held` in flight, and waits for its next tick, while
    // `tests.periodic` falls due.
    let mut jobs = periodic_registry(&database, &runs, &started, &release);
    let (held_started, mut held_starts) = mpsc::unbounded_channel();
    held(&mut jobs, "tests.held", held_started, &release);
    let (stop, running) = start(jobs, &database, &Arc::new(TestClock::default()));
    held_starts.recv().await.unwrap();
    db.owner_executes("UPDATE job_schedules SET next_run_at = now() WHERE name = 'tests.periodic'")
        .await;

    stop.send_replace(true);
    // Enough for the run in flight, and for a run of `tests.periodic`, were it claimed.
    release.add_permits(2);
    running.await.unwrap();

    assert_eq!(runs.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn platform_018_at_shutdown_a_periodic_run_still_going_at_the_deadline_is_released() {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let mut jobs = Jobs::new(&database, Duration::from_secs(86_400));
    let (started, mut starts) = mpsc::unbounded_channel();
    held(
        &mut jobs,
        "tests.held",
        started,
        &Arc::new(Semaphore::new(0)),
    );
    let clock = Arc::new(TestClock::default());
    let (stop, running) = start(jobs, &database, &clock);
    starts.recv().await.unwrap();

    stop.send_replace(true);
    clock.sleeping(GRACE).await;
    clock.advance(GRACE);
    running.await.unwrap();

    // Due and unclaimed, so another replica runs it at once.
    let schedule = db
        .owner_reads(
            "SELECT (claim_id IS NULL AND lease_expires_at IS NULL)::text || ' ' \
             || (next_run_at <= now())::text FROM job_schedules WHERE name = 'tests.held'",
        )
        .await;
    assert_eq!(schedule, ["true true"]);
}

#[tokio::test]
async fn platform_018_the_scheduler_stops_within_2_seconds_of_the_deadline_while_a_release_still_waits()
 {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let mut jobs = Jobs::new(&database, Duration::from_secs(86_400));
    let (started, mut starts) = mpsc::unbounded_channel();
    held(
        &mut jobs,
        "tests.held",
        started,
        &Arc::new(Semaphore::new(0)),
    );
    let clock = Arc::new(TestClock::default());
    let (stop, running) = start(jobs, &database, &clock);
    starts.recv().await.unwrap();
    let mut row = db
        .holding("SELECT 1 FROM job_schedules WHERE name = 'tests.held' FOR UPDATE")
        .await;
    let release = "UPDATE job_schedules SET claim_id = NULL";

    stop.send_replace(true);
    clock.sleeping(GRACE).await;
    clock.advance(GRACE);
    support::query_waits_on_a_lock(&db, release).await;
    clock.advance(RELEASES);
    running.await.unwrap();
    let waiting = support::queries_waiting_on_locks(&db).await;
    support::execute_on(&mut row, "ROLLBACK").await;

    assert!(
        waiting.iter().any(|query| query.contains(release)),
        "{waiting:?}"
    );
}

#[tokio::test]
async fn platform_018_an_insert_of_the_schedules_unanswered_at_the_deadline_is_given_up() {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let mut held = db.holding("LOCK TABLE job_schedules IN SHARE MODE").await;
    let insert = "INSERT INTO job_schedules";
    let clock = Arc::new(TestClock::default());
    let jobs = Jobs::new(&database, Duration::from_secs(86_400));
    let (stop, running) = start(jobs, &database, &clock);
    support::query_waits_on_a_lock(&db, insert).await;

    stop.send_replace(true);
    clock.sleeping(GRACE).await;
    clock.advance(GRACE);
    running.await.unwrap();
    let waiting = support::queries_waiting_on_locks(&db).await;
    support::execute_on(&mut held, "ROLLBACK").await;

    assert!(
        waiting.iter().any(|query| query.contains(insert)),
        "{waiting:?}"
    );
}

#[tokio::test]
async fn platform_018_a_claim_of_periodic_jobs_unanswered_at_the_deadline_is_given_up() {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    // A first replica inserts the schedules and runs each sweep once, which sets its next run an
    // hour on.
    let first = Arc::new(TestClock::default());
    let (stop_first, running_first) = start(
        Jobs::new(&database, Duration::from_secs(86_400)),
        &database,
        &first,
    );
    first.sleeping(TICK).await;
    stop_first.send_replace(true);
    running_first.await.unwrap();
    // A second replica finds nothing due at its first tick, then claims at its next one while a
    // lock holds every write of the schedules.
    let clock = Arc::new(TestClock::default());
    let (stop, running) = start(
        Jobs::new(&database, Duration::from_secs(86_400)),
        &database,
        &clock,
    );
    clock.sleeping(TICK).await;
    let mut held = db.holding("LOCK TABLE job_schedules IN SHARE MODE").await;
    let claim = "AND next_run_at <= now()";
    clock.advance(TICK);
    support::query_waits_on_a_lock(&db, claim).await;

    stop.send_replace(true);
    clock.sleeping(GRACE).await;
    clock.advance(GRACE);
    running.await.unwrap();
    let waiting = support::queries_waiting_on_locks(&db).await;
    support::execute_on(&mut held, "ROLLBACK").await;

    assert!(
        waiting.iter().any(|query| query.contains(claim)),
        "{waiting:?}"
    );
}

#[tokio::test]
async fn platform_013_a_run_of_scheduled_maintenance_runs_for_no_one() {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (ran, mut contexts) = mpsc::unbounded_channel();
    let mut jobs = Jobs::new(&database, Duration::from_secs(86_400));
    jobs.periodic(
        "tests.maintenance",
        Duration::from_secs(3_600),
        Duration::from_secs(3_600),
        move |context| {
            ran.send(context).unwrap();
            async { Ok(()) }
        },
    )
    .unwrap();
    let clock = Arc::new(TestClock::default());
    let (stop, running) = start(jobs, &database, &clock);

    let context = contexts.recv().await.unwrap();
    stop.send_replace(true);
    running.await.unwrap();

    assert_eq!(context.scope().user(), None);
    assert_eq!(context.scope().workspace(), None);
}

/// A job that only the test of the queued runs' count enqueues.
#[derive(Serialize, Deserialize)]
struct Counted;

impl Job for Counted {
    const KIND: &'static str = "tests.counted";
}

/// A job that only the test of the runs released at shutdown enqueues.
#[derive(Serialize, Deserialize)]
struct Released;

impl Job for Released {
    const KIND: &'static str = "tests.counted_released";
}

/// A job that only the test of a run whose outcome isn't recorded enqueues.
#[derive(Serialize, Deserialize)]
struct Unrecorded;

impl Job for Unrecorded {
    const KIND: &'static str = "tests.counted_unrecorded";
}

/// A job that only the test of a stale run's count enqueues.
#[derive(Serialize, Deserialize)]
struct Contested;

impl Job for Contested {
    const KIND: &'static str = "tests.counted_contested";
}

/// A job that only the test of a stale run released at shutdown enqueues.
#[derive(Serialize, Deserialize)]
struct ContestedReleased;

impl Job for ContestedReleased {
    const KIND: &'static str = "tests.counted_contested_released";
}

/// A job that only the test of a run whose job a deletion removed enqueues.
#[derive(Serialize, Deserialize)]
struct Forgotten;

impl Job for Forgotten {
    const KIND: &'static str = "tests.counted_forgotten";
}

/// A job that only the test of the line of a stale run that fails for good enqueues.
#[derive(Serialize, Deserialize)]
struct ContestedDoomed;

impl Job for ContestedDoomed {
    const KIND: &'static str = "tests.logged_contested_doomed";
}

/// A job that only the test of the line of a stale run that fails enqueues.
#[derive(Serialize, Deserialize)]
struct ContestedFlaky;

impl Job for ContestedFlaky {
    const KIND: &'static str = "tests.logged_contested_flaky";
}

/// A job that only the test of the lines of failures that the queue records enqueues.
#[derive(Serialize, Deserialize)]
struct Failing;

impl Job for Failing {
    const KIND: &'static str = "tests.logged_failing";
}

/// A job that only the test of the lines of failures that the queue can't record enqueues.
#[derive(Serialize, Deserialize)]
struct FailingUnrecorded;

impl Job for FailingUnrecorded {
    const KIND: &'static str = "tests.logged_failing_unrecorded";
}

/// A registry whose one queued job is `J`, whose runs `steering` steers, beside `platform`'s
/// sweeps.
fn steered<J: Job>(database: &Database, steering: &Arc<Steering>) -> Jobs {
    let mut jobs = Jobs::new(database, Duration::from_secs(86_400));
    let steering = steering.clone();
    jobs.queued(move |context, _: J| {
        let steering = steering.clone();
        async move { steering.run(context, J::KIND.to_owned()).await }
    })
    .unwrap();
    jobs
}

/// The runs of `kind` that `platform.job_runs` has counted, as each outcome and its count, such
/// as `succeeded 1`, in the order of those texts.
fn counted(kind: &str) -> Vec<String> {
    let mut runs: Vec<String> = testing::recorded("platform.job_runs")
        .into_iter()
        .filter(|point| point.labels.get(names::JOB_KIND).map(String::as_str) == Some(kind))
        .map(|point| format!("{} {}", point.labels[names::JOB_OUTCOME], point.value))
        .collect();
    runs.sort();
    runs
}

/// The lines that the runs of `kind` wrote, each as its level, its message and its failure, such
/// as `WARN job failed, and runs again later: internal error: the probe failed`, in the order of
/// those texts: the runs run on the test's thread, and the kind is the test's own (TEST-06).
fn lines_of(kind: &str) -> Vec<String> {
    let mut lines: Vec<String> = testing::logged_on_this_thread()
        .into_iter()
        .filter(|line| line[names::JOB_KIND] == kind)
        .map(|line| {
            format!(
                "{} {}: {}",
                line["level"].as_str().unwrap_or("-"),
                line["message"].as_str().unwrap_or("-"),
                line[names::EXCEPTION_MESSAGE].as_str().unwrap_or("-"),
            )
        })
        .collect();
    lines.sort();
    lines
}

/// Inserts a job of `J` at its last attempt, whose replica stopped during it: its lease ran out.
async fn lost_last_attempt<J: Job>(db: &TestDatabase) {
    db.owner_executes(&format!(
        "INSERT INTO jobs (kind, payload, attempts, claim_id, lease_expires_at) \
         VALUES ('{}', 'null', {}, gen_random_uuid(), now() - interval '1 second')",
        J::KIND,
        J::MOST_ATTEMPTS
    ))
    .await;
}

#[tokio::test]
async fn platform_020_a_run_whose_outcome_the_queue_records_is_counted_by_its_kind_and_outcome() {
    testing::install(Service {
        name: "api",
        version: "0.0.0",
    })
    .unwrap();
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let mut jobs = Jobs::new(&database, Duration::from_secs(86_400));
    // A run that fails, and runs again later; two that fail for good; and three that succeed:
    // each outcome a number of times of its own, so that counts which gave an outcome another's
    // label differ from these.
    let mut results = VecDeque::new();
    results.push_back(Err(JobFailure::Transient(Internal::new("the run failed"))));
    for _ in 0..2 {
        results.push_back(Err(JobFailure::Permanent(Internal::new(
            "the run failed for good",
        ))));
    }
    for _ in 0..3 {
        results.push_back(Ok(()));
    }
    let results = Mutex::new(results);
    jobs.queued(move |_, Counted| {
        let result = results.lock().unwrap().pop_front().unwrap();
        async move { result }
    })
    .unwrap();
    for _ in 0..6 {
        enqueue(&database, JobScope::for_tests(), &Counted).await;
    }

    let clock: SharedClock = Arc::new(TestClock::default());
    jobs.run_pending(&database, &clock).await;

    assert_eq!(
        counted(Counted::KIND),
        ["dead_lettered 2", "retried 1", "succeeded 3"]
    );
}

#[tokio::test]
async fn platform_020_a_periodic_run_that_fails_is_counted_as_failed() {
    testing::install(Service {
        name: "api",
        version: "0.0.0",
    })
    .unwrap();
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let mut jobs = Jobs::new(&database, Duration::from_secs(86_400));
    let (started, mut starts) = mpsc::unbounded_channel();
    let hour = Duration::from_secs(3_600);
    jobs.periodic("tests.counted_failing", hour, hour, move |_| {
        let started = started.clone();
        async move {
            started.send(()).unwrap();
            Err(Internal::new("the periodic job failed"))
        }
    })
    .unwrap();

    let (stop, running) = start(jobs, &database, &Arc::new(TestClock::default()));
    starts.recv().await.unwrap();
    stop.send_replace(true);
    running.await.unwrap();

    assert_eq!(counted("tests.counted_failing"), ["failed 1"]);
}

#[tokio::test]
async fn platform_020_a_run_still_going_at_the_shutdown_s_deadline_is_counted_as_released() {
    testing::install(Service {
        name: "api",
        version: "0.0.0",
    })
    .unwrap();
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let mut jobs = Jobs::new(&database, Duration::from_secs(86_400));
    let (started, mut starts) = mpsc::unbounded_channel();
    // A queued run and a periodic one, neither of which ends on its own.
    let queued = started.clone();
    jobs.queued(move |_, Released| {
        queued.send(()).unwrap();
        std::future::pending()
    })
    .unwrap();
    held(
        &mut jobs,
        "tests.counted_held",
        started,
        &Arc::new(Semaphore::new(0)),
    );
    enqueue(&database, JobScope::for_tests(), &Released).await;
    let clock = Arc::new(TestClock::default());
    let (stop, running) = start(jobs, &database, &clock);
    starts.recv().await.unwrap();
    starts.recv().await.unwrap();

    stop.send_replace(true);
    clock.sleeping(GRACE).await;
    clock.advance(GRACE);
    running.await.unwrap();

    assert_eq!(counted(Released::KIND), ["released 1"]);
    assert_eq!(counted("tests.counted_held"), ["released 1"]);
}

#[tokio::test]
async fn platform_020_a_run_whose_outcome_the_queue_doesn_t_record_isn_t_counted() {
    testing::install(Service {
        name: "api",
        version: "0.0.0",
    })
    .unwrap();
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let mut jobs = Jobs::new(&database, Duration::from_secs(86_400));
    jobs.queued(|_, Unrecorded| async { Ok::<(), JobFailure>(()) })
        .unwrap();
    enqueue(&database, JobScope::for_tests(), &Unrecorded).await;
    // The statement that records a success deletes the job's row, which `app` then may not do.
    db.owner_executes("REVOKE DELETE ON jobs FROM app").await;

    let clock: SharedClock = Arc::new(TestClock::default());
    let runs = jobs.run_pending(&database, &clock).await;

    assert_eq!(runs, 1);
    assert_eq!(counted(Unrecorded::KIND), Vec::<String>::new());
}

#[tokio::test]
async fn platform_020_a_stale_run_isn_t_counted() {
    testing::install(Service {
        name: "api",
        version: "0.0.0",
    })
    .unwrap();
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (stale, mut stale_starts) = Steering::new(&[Act::Wait]);
    let (fresh, _fresh_starts) = Steering::new(&[Act::Fail]);
    enqueue(&database, JobScope::for_tests(), &Contested).await;
    let clock = Arc::new(TestClock::default());
    let (stop, running) = start(steered::<Contested>(&database, &stale), &database, &clock);
    stale_starts.recv().await.unwrap();
    // As if the first replica stopped without ending or releasing the run: once its lease ran
    // out, another replica runs the job again, and that run fails.
    db.owner_executes("UPDATE jobs SET lease_expires_at = now() - interval '1 second'")
        .await;
    let other: SharedClock = Arc::new(TestClock::default());
    steered::<Contested>(&database, &fresh)
        .run_pending(&database, &other)
        .await;

    // The stale run succeeds.
    stale.release.add_permits(1);
    stop.send_replace(true);
    running.await.unwrap();

    assert_eq!(counted(Contested::KIND), ["retried 1"]);
}

#[tokio::test]
async fn platform_020_a_stale_run_that_fails_for_good_writes_no_dead_letter_line() {
    testing::install(Service {
        name: "api",
        version: "0.0.0",
    })
    .unwrap();
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (stale, mut stale_starts) = Steering::new(&[Act::WaitThenFailForGood]);
    let (fresh, _fresh_starts) = Steering::new(&[Act::Fail]);
    enqueue(&database, JobScope::for_tests(), &ContestedDoomed).await;
    let clock = Arc::new(TestClock::default());
    let (stop, running) = start(
        steered::<ContestedDoomed>(&database, &stale),
        &database,
        &clock,
    );
    stale_starts.recv().await.unwrap();
    // As if the first replica stopped without ending or releasing the run: once its lease ran
    // out, another replica runs the job again, and that run fails, and is retried.
    db.owner_executes("UPDATE jobs SET lease_expires_at = now() - interval '1 second'")
        .await;
    let other: SharedClock = Arc::new(TestClock::default());
    steered::<ContestedDoomed>(&database, &fresh)
        .run_pending(&database, &other)
        .await;

    // The stale run fails for good.
    stale.release.add_permits(1);
    stop.send_replace(true);
    running.await.unwrap();

    assert_eq!(
        lines_of(ContestedDoomed::KIND),
        [
            "WARN job failed after its run lost its claim, so the failure changes nothing: \
             internal error: the probe failed for good",
            "WARN job failed, and runs again later: internal error: the probe failed",
        ]
    );
}

#[tokio::test]
async fn platform_020_a_stale_run_that_fails_writes_no_retry_line() {
    testing::install(Service {
        name: "api",
        version: "0.0.0",
    })
    .unwrap();
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (stale, mut stale_starts) = Steering::new(&[Act::WaitThenFail]);
    let (fresh, _fresh_starts) = Steering::new(&[Act::FailForGood]);
    enqueue(&database, JobScope::for_tests(), &ContestedFlaky).await;
    let clock = Arc::new(TestClock::default());
    let (stop, running) = start(
        steered::<ContestedFlaky>(&database, &stale),
        &database,
        &clock,
    );
    stale_starts.recv().await.unwrap();
    // As if the first replica stopped without ending or releasing the run: once its lease ran
    // out, another replica runs the job again, and that run fails for good.
    db.owner_executes("UPDATE jobs SET lease_expires_at = now() - interval '1 second'")
        .await;
    let other: SharedClock = Arc::new(TestClock::default());
    steered::<ContestedFlaky>(&database, &fresh)
        .run_pending(&database, &other)
        .await;

    // The stale run fails.
    stale.release.add_permits(1);
    stop.send_replace(true);
    running.await.unwrap();

    assert_eq!(
        lines_of(ContestedFlaky::KIND),
        [
            "ERROR job dead-lettered: internal error: the probe failed for good",
            "WARN job failed after its run lost its claim, so the failure changes nothing: \
             internal error: the probe failed",
        ]
    );
}

#[tokio::test]
async fn platform_020_a_failure_that_the_queue_records_writes_the_line_of_its_outcome() {
    testing::install(Service {
        name: "api",
        version: "0.0.0",
    })
    .unwrap();
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    // A run that fails, and runs again later; one that fails for good; and a job whose last
    // attempt's replica stopped, which moves to the dead-letter state without running.
    let (steering, _starts) = Steering::new(&[Act::Fail, Act::FailForGood]);
    enqueue(&database, JobScope::for_tests(), &Failing).await;
    enqueue(&database, JobScope::for_tests(), &Failing).await;
    lost_last_attempt::<Failing>(&db).await;

    let clock: SharedClock = Arc::new(TestClock::default());
    steered::<Failing>(&database, &steering)
        .run_pending(&database, &clock)
        .await;

    assert_eq!(
        lines_of(Failing::KIND),
        [
            "ERROR job dead-lettered: internal error: the probe failed for good",
            "ERROR job dead-lettered: the replica of its last attempt stopped during it",
            "WARN job failed, and runs again later: internal error: the probe failed",
        ]
    );
}

#[tokio::test]
async fn platform_020_a_failure_whose_outcome_the_queue_can_t_record_writes_only_that_warning() {
    testing::install(Service {
        name: "api",
        version: "0.0.0",
    })
    .unwrap();
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    // A run that fails; one that fails for good; and a job whose last attempt's replica stopped.
    let (steering, _starts) = Steering::new(&[Act::Fail, Act::FailForGood]);
    enqueue(&database, JobScope::for_tests(), &FailingUnrecorded).await;
    enqueue(&database, JobScope::for_tests(), &FailingUnrecorded).await;
    lost_last_attempt::<FailingUnrecorded>(&db).await;
    // The statements that record a failure set columns that `app` then may not update, while a
    // claim sets only those it still may.
    db.owner_executes("REVOKE UPDATE ON jobs FROM app").await;
    db.owner_executes("GRANT UPDATE (claim_id, lease_expires_at, attempts) ON jobs TO app")
        .await;

    let clock: SharedClock = Arc::new(TestClock::default());
    let runs = steered::<FailingUnrecorded>(&database, &steering)
        .run_pending(&database, &clock)
        .await;

    assert_eq!(runs, 3);
    assert_eq!(lines_of(FailingUnrecorded::KIND), Vec::<String>::new());
    let unrecorded = testing::logged_on_this_thread()
        .into_iter()
        .filter(|line| {
            line["message"]
                == "can't record a job's outcome, so it runs again once its lease runs out"
        })
        .count();
    assert_eq!(unrecorded, 3);
}

#[tokio::test]
async fn platform_020_a_run_whose_job_a_deletion_removed_isn_t_counted() {
    testing::install(Service {
        name: "api",
        version: "0.0.0",
    })
    .unwrap();
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (steering, mut starts) = Steering::new(&[Act::Wait]);
    let user = UserId::from_uuid(uuid::Uuid::from_u128(7));
    #[expect(
        clippy::disallowed_methods,
        reason = "the test enqueues a job for a user, whose jobs the deletion of their account removes"
    )]
    let principal = Principal::new(user, SessionId::from_uuid(uuid::Uuid::from_u128(8)));
    enqueue(&database, principal.job_scope(), &Forgotten).await;
    let clock = Arc::new(TestClock::default());
    let (stop, running) = start(
        steered::<Forgotten>(&database, &steering),
        &database,
        &clock,
    );
    starts.recv().await.unwrap();
    // The deletion of the user's account removes their jobs while the run goes on.
    let mut uow = database.begin(&support::client(), None).await.unwrap();
    jobs::forget_user(&mut uow, user).await.unwrap();
    uow.commit().await.unwrap();

    // The run succeeds.
    steering.release.add_permits(1);
    stop.send_replace(true);
    running.await.unwrap();

    assert_eq!(counted(Forgotten::KIND), Vec::<String>::new());
}

#[tokio::test]
async fn platform_020_a_stale_periodic_run_isn_t_counted() {
    testing::install(Service {
        name: "api",
        version: "0.0.0",
    })
    .unwrap();
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let name = "tests.counted_contested_periodic";
    let (started, mut starts) = mpsc::unbounded_channel();
    let release = Arc::new(Semaphore::new(0));
    let mut jobs = Jobs::new(&database, Duration::from_secs(86_400));
    held(&mut jobs, name, started, &release);
    let clock = Arc::new(TestClock::default());
    let (stop, running) = start(jobs, &database, &clock);
    starts.recv().await.unwrap();
    // As if the run's lease ran out and another replica claimed the job. The test writes that
    // claim itself: once the lease ran out, this replica's scheduler, woken as its sweeps end,
    // could claim the job again before another replica did.
    db.owner_executes(&format!(
        "UPDATE job_schedules SET claim_id = gen_random_uuid(), \
         lease_expires_at = now() + interval '1 hour' WHERE name = '{name}'"
    ))
    .await;

    // The stale run succeeds.
    release.add_permits(1);
    stop.send_replace(true);
    running.await.unwrap();

    assert_eq!(counted(name), Vec::<String>::new());
}

#[tokio::test]
async fn platform_020_a_stale_run_still_going_at_the_shutdown_s_deadline_isn_t_counted() {
    testing::install(Service {
        name: "api",
        version: "0.0.0",
    })
    .unwrap();
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let mut jobs = Jobs::new(&database, Duration::from_secs(86_400));
    let (started, mut starts) = mpsc::unbounded_channel();
    // A queued run and a periodic one, neither of which ends on its own.
    let queued = started.clone();
    jobs.queued(move |_, ContestedReleased| {
        queued.send(()).unwrap();
        std::future::pending()
    })
    .unwrap();
    let name = "tests.counted_contested_held";
    held(&mut jobs, name, started, &Arc::new(Semaphore::new(0)));
    enqueue(&database, JobScope::for_tests(), &ContestedReleased).await;
    let clock = Arc::new(TestClock::default());
    let (stop, running) = start(jobs, &database, &clock);
    starts.recv().await.unwrap();
    starts.recv().await.unwrap();
    // As if each run's lease ran out and another replica claimed its job.
    db.owner_executes(
        "UPDATE jobs SET claim_id = gen_random_uuid(), lease_expires_at = now() + interval '1 hour'",
    )
    .await;
    db.owner_executes(&format!(
        "UPDATE job_schedules SET claim_id = gen_random_uuid(), \
         lease_expires_at = now() + interval '1 hour' WHERE name = '{name}'"
    ))
    .await;

    stop.send_replace(true);
    clock.sleeping(GRACE).await;
    clock.advance(GRACE);
    running.await.unwrap();

    assert_eq!(counted(ContestedReleased::KIND), Vec::<String>::new());
    assert_eq!(counted(name), Vec::<String>::new());
}

#[tokio::test]
async fn platform_020_a_runs_span_links_to_the_trace_that_enqueued_it() {
    let collector = Collector::start().await.unwrap();
    let database = TestDatabase::migrated().await;
    let to = mailbox::address("linked");
    let trace = "4bf92f3577b34da6a3ce929d0e0e4736";
    let payload = json!({
        "message_id": "<linked@example.com>",
        "email": {
            "to": to,
            "subject": "Linked",
            "text": "A linked run.",
            "html": "<p>A linked run.</p>",
        },
    });
    support::jobs::enqueued(
        &database,
        &payload,
        &format!("00-{trace}-00f067aa0ba902b7-01"),
    )
    .await;

    let _server = database.exporting_to(&collector, &[]).await;
    let received = collector
        .wait_for(|received| {
            received
                .spans()
                .iter()
                .any(|(_, span)| span.name == "platform.send_email")
        })
        .await;

    let (_, span) = received
        .spans()
        .into_iter()
        .find(|(_, span)| span.name == "platform.send_email")
        .unwrap();
    assert_eq!(span.links.len(), 1);
    assert_eq!(hex(&span.links[0].trace_id), trace);
    assert_eq!(hex(&span.links[0].span_id), "00f067aa0ba902b7");
    assert_ne!(hex(&span.trace_id), trace);
    assert_eq!(
        attribute(&span.attributes, names::JOB_KIND).as_deref(),
        Some("platform.send_email")
    );
    assert_eq!(mailbox::to(&to).await.len(), 1);
}

/// The value of the gauge `platform.job_delay` in each export of `received` that holds it, in
/// the order of the exports.
fn job_delays(received: &Received) -> Vec<i64> {
    received
        .metrics
        .iter()
        .filter_map(|export| {
            let delay = export
                .resource_metrics
                .iter()
                .flat_map(|resource| &resource.scope_metrics)
                .flat_map(|scope| &scope.metrics)
                .find(|metric| metric.name == "platform.job_delay")?;
            let Some(metric::Data::Gauge(gauge)) = &delay.data else {
                return None;
            };
            match gauge.data_points.last()?.value {
                Some(number_data_point::Value::AsInt(seconds)) => Some(seconds),
                _ => None,
            }
        })
        .collect()
}

#[tokio::test]
async fn platform_112_serve_records_how_long_the_job_that_waited_longest_has_waited() {
    let collector = Collector::start().await.unwrap();
    let database = TestDatabase::migrated().await;
    // Of a kind that no registry holds, which no dispatcher claims: of the jobs that wait to run,
    // the one whose claim's lease ran out waited longest, then one that no claim holds, while a
    // dead letter and a job whose claim's lease holds it waited longer.
    database
        .owner_executes(
            "INSERT INTO jobs (kind, payload, run_at, state, dead_at, claim_id, lease_expires_at) \
             VALUES \
             ('tests.unknown', '{}', now() - interval '90 minutes', 'waiting', NULL, \
              gen_random_uuid(), now() - interval '1 minute'), \
             ('tests.unknown', '{}', now() - interval '1 hour', 'waiting', NULL, NULL, NULL), \
             ('tests.unknown', '{}', now() - interval '10 minutes', 'waiting', NULL, NULL, NULL), \
             ('tests.unknown', '{}', now() - interval '2 hours', 'dead', now(), NULL, NULL), \
             ('tests.unknown', '{}', now() - interval '2 hours', 'waiting', NULL, \
              gen_random_uuid(), now() + interval '1 hour')",
        )
        .await;

    let server = database.exporting_to(&collector, &[]).await;
    // The metrics go out every 15 seconds, as the records do, so the third export that holds the
    // gauge holds a later record than the first, and the second may.
    let grown = |delays: &[i64]| {
        delays.len() >= 3 || matches!(delays, [first, .., last] if *last >= first + 15)
    };
    let received = collector
        .wait_for(|received| grown(&job_delays(received)))
        .await;
    server.stop().await;
    let since = database
        .owner_reads(
            "SELECT floor(extract(epoch FROM now() - run_at))::bigint::text FROM jobs \
             WHERE kind = 'tests.unknown' AND state = 'waiting' AND lease_expires_at <= now()",
        )
        .await
        .remove(0);

    let delays = job_delays(&received);
    let since: i64 = since.parse().unwrap();
    let (first, last) = (delays[0], delays[delays.len() - 1]);
    assert!(
        (5_400..=since).contains(&first),
        "{delays:?} of at most {since}"
    );
    assert!(
        (first + 15..=since).contains(&last),
        "{delays:?} of at most {since}"
    );
}

/// The seconds that a watcher of `platform.job_delay` of the test's own records, reading
/// `database` on `clock`, a message for each record (TEST-07).
fn delays_recorded(database: Database, clock: &Arc<TestClock>) -> mpsc::UnboundedReceiver<u64> {
    let (recorded, records) = mpsc::unbounded_channel();
    testing::watch_job_delay(database, clock.clone(), move |seconds| {
        recorded.send(seconds).unwrap();
    });
    records
}

#[tokio::test]
async fn platform_112_the_delay_is_recorded_at_once_and_every_15_seconds_after() {
    let db = TestDatabase::migrated().await;
    let clock = Arc::new(TestClock::default());
    // A job of a kind that no release runs, whose run_at is an hour away.
    db.owner_executes(
        "INSERT INTO jobs (kind, payload, run_at) \
         VALUES ('tests.unknown', '{}', now() + interval '1 hour')",
    )
    .await;
    let mut records = delays_recorded(db.app().await, &clock);

    // The watcher starts its sleep after it records, so a sleep that waits while no record has
    // come started first.
    let first = tokio::select! {
        biased;
        first = records.recv() => first,
        () = clock.sleeping(DELAY_EVERY) => None,
    };
    // The one job hasn't passed its run_at, so each record is 0.
    assert_eq!(first, Some(0));

    clock.advance(DELAY_EVERY - Duration::from_secs(1));
    // A second short of 15 seconds, the sleep still waits, and nothing more has been recorded.
    let early = tokio::select! {
        biased;
        early = records.recv() => early,
        () = clock.sleeping(DELAY_EVERY) => None,
    };
    assert_eq!(early, None);

    clock.advance(Duration::from_secs(1));
    let second = records.recv().await;
    assert_eq!(second, Some(0));
}

#[tokio::test]
async fn platform_112_the_delay_is_that_of_the_job_that_waited_longest_of_any_kind() {
    let db = TestDatabase::migrated().await;
    let clock = Arc::new(TestClock::default());
    // Of kinds that no release runs.
    db.owner_executes(
        "INSERT INTO jobs (kind, payload, run_at) \
         VALUES ('tests.unknown', '{}', now() - interval '90 minutes')",
    )
    .await;
    let mut records = delays_recorded(db.app().await, &clock);

    let first = records.recv().await.unwrap();
    // A job of another kind that has waited longer is the one that the next record measures.
    db.owner_executes(
        "INSERT INTO jobs (kind, payload, run_at) \
         VALUES ('tests.other', '{}', now() - interval '2 hours')",
    )
    .await;
    clock.sleeping(DELAY_EVERY).await;
    clock.advance(DELAY_EVERY);
    let second = records.recv().await.unwrap();
    let waited = |kind: &str| {
        format!(
            "SELECT floor(extract(epoch FROM now() - run_at))::bigint::text FROM jobs \
             WHERE kind = '{kind}'"
        )
    };
    let unknown = db.owner_reads(&waited("tests.unknown")).await.remove(0);
    let other = db.owner_reads(&waited("tests.other")).await.remove(0);

    let (unknown, other): (u64, u64) = (unknown.parse().unwrap(), other.parse().unwrap());
    assert!(
        (5_400..=unknown).contains(&first),
        "{first} of at most {unknown}"
    );
    assert!(
        (7_200..=other).contains(&second),
        "{second} of at most {other}"
    );
}

#[tokio::test]
async fn platform_020_the_span_of_a_run_that_fails_carries_an_error_status() {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (steering, _starts) = Steering::new(&[Act::Fail]);
    let jobs = registry(&database, &steering);
    let clock: SharedClock = Arc::new(TestClock::default());
    enqueue(&database, JobScope::for_tests(), &probe("traced")).await;
    let spans = EndedSpans::default();

    async {
        jobs.run_pending(&database, &clock).await;
        db.owner_executes("UPDATE jobs SET run_at = now()").await;
        jobs.run_pending(&database, &clock).await;
    }
    .with_subscriber(spans.dispatch())
    .await;

    // The first run fails, and the second succeeds.
    assert_eq!(spans.statuses(Probe::KIND), ["error", "unset"]);
}

#[tokio::test]
async fn platform_020_the_span_of_a_run_that_dead_letters_a_lost_last_attempt_carries_an_error_status()
 {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let (steering, _starts) = Steering::new(&[]);
    // A job at its last attempt, whose replica stopped during it: its lease ran out.
    db.owner_executes(&format!(
        "INSERT INTO jobs (kind, payload, attempts, claim_id, lease_expires_at) \
         VALUES ('tests.probe', '{{\"label\": \"lost\"}}', {}, gen_random_uuid(), \
         now() - interval '1 second')",
        Probe::MOST_ATTEMPTS
    ))
    .await;
    let clock: SharedClock = Arc::new(TestClock::default());
    let spans = EndedSpans::default();

    registry(&database, &steering)
        .run_pending(&database, &clock)
        .with_subscriber(spans.dispatch())
        .await;

    assert_eq!(spans.statuses(Probe::KIND), ["error"]);
}

#[tokio::test]
async fn platform_020_the_span_of_a_periodic_run_that_fails_carries_an_error_status() {
    let db = TestDatabase::migrated().await;
    let database = db.app().await;
    let mut jobs = Jobs::new(&database, Duration::from_secs(86_400));
    let (started, mut starts) = mpsc::unbounded_channel();
    let hour = Duration::from_secs(3_600);
    jobs.periodic("tests.failing", hour, hour, move |_| {
        let started = started.clone();
        async move {
            started.send(()).unwrap();
            Err(Internal::new("the periodic job failed"))
        }
    })
    .unwrap();
    let spans = EndedSpans::default();
    // The scheduler runs each periodic job in a task of its own, which runs on the test's thread.
    let on_this_thread = tracing::dispatcher::set_default(&spans.dispatch());

    let (stop, running) = start(jobs, &database, &Arc::new(TestClock::default()));
    starts.recv().await.unwrap();
    stop.send_replace(true);
    running.await.unwrap();
    drop(on_this_thread);

    assert_eq!(spans.statuses("tests.failing"), ["error"]);
    // A sweep, due at once too, succeeds.
    assert_eq!(
        spans.statuses("platform.expire_rate_limit_buckets"),
        ["unset"]
    );
}

#[tokio::test]
async fn obs_07_a_job_stores_the_trace_context_that_enqueued_it() {
    let api = Api::new().await;

    // A registration with email on enqueues the job that sends its first code (AUTH-027).
    let response = api
        .post("/v1/users", &users::registration("ada@example.com"))
        .send()
        .await;

    assert_eq!(response.status, 201);
    // `server-timing: trace;desc=00-<trace ID>-<span ID>-<flags>` (API-16).
    let trace_id = response.header("server-timing").split('-').nth(1).unwrap();
    let traceparents = api
        .database()
        .owner_reads("SELECT traceparent FROM jobs WHERE kind = 'auth.send_verification_code'")
        .await;
    assert_eq!(traceparents.len(), 1);
    assert_eq!(traceparents[0].split('-').nth(1), Some(trace_id));
}
