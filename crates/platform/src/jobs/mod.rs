//! Background jobs (the platform spec's "Jobs" and "The job queue", ADR-0013): queued jobs, which a
//! unit of work enqueues and every replica's dispatcher runs at least once, and periodic jobs,
//! which the replicas' schedulers run once per interval across the fleet.

mod context;
mod dispatcher;
mod enqueue;
mod runs;
mod scheduler;
mod sweeps;

pub use context::{JobContext, JobScope};
pub use enqueue::{forget_user, forget_workspace};

use std::{collections::HashMap, future::Future, sync::Arc, time::Duration};

use serde::{Serialize, de::DeserializeOwned};
use tokio::sync::watch;

use crate::{
    authn::BoxFuture,
    clock::SharedClock,
    db::Database,
    errors::Internal,
    rate_limit::Checked,
    telemetry::{
        metrics::{Counter, Gauge, Histogram},
        names,
    },
};

/// How often a run renews its lease.
const RENEWAL: Duration = Duration::from_secs(20);

/// How often each replica records how long the longest-waiting job has waited.
const DELAY_EVERY: Duration = Duration::from_secs(15);

/// How long the dispatcher and the scheduler each wait, after the deadline, for the releases of
/// the claims that `Runs::drain` returns (PLATFORM-018).
const RELEASE_WITHIN: Duration = Duration::from_secs(2);

static RUNS: Counter<2> = Counter::new(
    "platform.job_runs",
    "{run}",
    "Job runs whose outcome the job queue's statement recorded, by the job's kind and that \
     outcome: succeeded, retried, dead_lettered, failed for a periodic run, or released at \
     shutdown (PLATFORM-020).",
    [names::JOB_KIND, names::JOB_OUTCOME],
);

static DURATION: Histogram<1> = Histogram::new(
    "platform.job_duration",
    "s",
    "How long each job run took, by the job's kind.",
    [names::JOB_KIND],
    &[
        0.01, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 30.0, 60.0, 120.0, 300.0,
    ],
);

static DELAY: Gauge<0> = Gauge::new(
    "platform.job_delay",
    "s",
    "How long the longest-waiting job of any kind that no lease holds has waited past its \
     run_at, 0 when none waits, recorded by each replica every 15 seconds.",
    [],
);

/// The payload of a queued job, which a module, or an area of `platform`, declares for each kind
/// of job it enqueues. A payload type changes only by adding fields that may be absent, so a
/// replica of the previous release still runs a job that the new release enqueued; any other
/// change is a new kind.
///
/// A job whose run sends an email implements `Job<Checked>`, which only
/// [`UnitOfWork::enqueue_email`](crate::db::UnitOfWork::enqueue_email) enqueues, given a
/// `Checked`, the proof that the email may be sent, and only [`Jobs::queued_email`] registers,
/// whose handler gets one to send with; any other job implements `Job`, which `enqueue` enqueues
/// and `queued` registers. The dispatcher finds a job's handler by its kind alone, so it gives a
/// handler that `queued_email` registered a proof only for a job whose `may_send` is true, which
/// `enqueue` writes false (PLATFORM-114, SEC-13, ADR-0273).
#[diagnostic::on_unimplemented(
    message = "`{Self}` isn't a `Job<{Proof}>`",
    note = "a job whose run sends an email implements `Job<Checked>`, which `UnitOfWork::enqueue_email` enqueues and `Jobs::queued_email` registers, and any other implements `Job`, which `enqueue` and `queued` take (SEC-13)"
)]
pub trait Job<Proof = ()>: Serialize + DeserializeOwned + Send + 'static {
    /// The kind: `<module>.<name>` for a module's job, and `platform.<name>` for one of
    /// `platform`'s, such as `platform.send_email`.
    const KIND: &'static str;
    /// The most attempts its runs make before it moves to the dead-letter state (PLATFORM-014).
    const MOST_ATTEMPTS: u32 = 10;
    /// How long one run may take before it is cancelled, and fails (PLATFORM-017).
    const TIME_LIMIT: Duration = Duration::from_secs(300);
}

/// Why a run failed.
#[derive(Debug, thiserror::Error)]
pub enum JobFailure {
    /// A failure that another attempt may not meet, such as a server that didn't answer: the job
    /// runs again after a backoff, until its last attempt.
    #[error(transparent)]
    Transient(Internal),
    /// A failure that every attempt would meet, such as a recipient that the mail server
    /// refuses: the job moves to the dead-letter state at once (PLATFORM-014).
    #[error(transparent)]
    Permanent(Internal),
}

impl From<Internal> for JobFailure {
    fn from(error: Internal) -> Self {
        Self::Transient(error)
    }
}

/// A job's kind, or a periodic job's name, that is registered twice.
#[derive(Debug, thiserror::Error)]
#[error("the job {0} is registered twice")]
pub struct Duplicate(&'static str);

/// What a kind's registration builds around the handler that it took, which the dispatcher calls
/// for each run of a job of the kind with the run's context, the job's payload and its
/// `may_send`: it reads the payload and calls the handler, but for a job of a kind that
/// `Jobs::queued_email` registered whose `may_send` is false, whose run fails before either
/// (PLATFORM-114).
type QueuedRun = Arc<
    dyn Fn(JobContext, serde_json::Value, bool) -> BoxFuture<'static, Result<(), JobFailure>>
        + Send
        + Sync,
>;

type PeriodicRun =
    Arc<dyn Fn(JobContext) -> BoxFuture<'static, Result<(), Internal>> + Send + Sync>;

/// A kind of queued job, with what runs its jobs.
#[derive(Clone)]
struct Queued {
    kind: &'static str,
    most_attempts: u32,
    time_limit: Duration,
    run: QueuedRun,
}

/// A periodic job, with its handler.
#[derive(Clone)]
struct Periodic {
    name: &'static str,
    interval: Duration,
    time_limit: Duration,
    run: PeriodicRun,
}

/// Every job's handler, in one registry (ADR-0013), which the composition root fills and `serve`
/// runs.
pub struct Jobs {
    queued: HashMap<&'static str, Queued>,
    periodic: HashMap<&'static str, Periodic>,
}

impl Jobs {
    /// The registry, holding `platform`'s sweeps of its own tables on `database`, which delete
    /// the dead letters older than `retention` (PLATFORM-019).
    pub fn new(database: &Database, retention: Duration) -> Self {
        let mut jobs = Self {
            queued: HashMap::new(),
            periodic: HashMap::new(),
        };
        sweeps::register(&mut jobs, database, retention);
        jobs
    }

    /// Registers `handler` for the jobs of kind `J`. A payload that doesn't read as a `J` fails
    /// at once, since every attempt would read it the same way.
    pub fn queued<J, F, Fut>(&mut self, handler: F) -> Result<(), Duplicate>
    where
        J: Job,
        F: Fn(JobContext, J) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), JobFailure>> + Send + 'static,
    {
        let handler = Arc::new(handler);
        self.register::<J, ()>(Arc::new(move |context, payload, _may_send| {
            let handler = handler.clone();
            Box::pin(async move { handler(context, decode(payload)?).await })
        }))
    }

    /// Registers `handler` for the jobs of kind `J`, whose run sends an email, as `queued`
    /// registers a job, handing it a `Checked` to send with for each run of a job whose
    /// `may_send` is true, as `UnitOfWork::enqueue_email` writes it. The run of a job of the kind
    /// whose `may_send` is false, as
    /// `UnitOfWork::enqueue` writes it, fails at once, before its payload is read, and the handler
    /// doesn't run, since every attempt would read the same row (PLATFORM-114, SEC-13, ADR-0273).
    pub fn queued_email<J, F, Fut>(&mut self, handler: F) -> Result<(), Duplicate>
    where
        J: Job<Checked>,
        F: Fn(JobContext, J, Checked) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), JobFailure>> + Send + 'static,
    {
        let handler = Arc::new(handler);
        self.register::<J, Checked>(Arc::new(move |context, payload, may_send| {
            let handler = handler.clone();
            Box::pin(async move {
                if !may_send {
                    return Err(JobFailure::Permanent(Internal::new(NO_PROOF)));
                }
                handler(context, decode(payload)?, Checked::new()).await
            })
        }))
    }

    /// Registers `run` as what runs the jobs of kind `J`.
    fn register<J: Job<P>, P>(&mut self, run: QueuedRun) -> Result<(), Duplicate> {
        if self.queued.contains_key(J::KIND) {
            return Err(Duplicate(J::KIND));
        }
        self.queued.insert(
            J::KIND,
            Queued {
                kind: J::KIND,
                most_attempts: J::MOST_ATTEMPTS,
                time_limit: J::TIME_LIMIT,
                run,
            },
        );
        Ok(())
    }

    /// Registers `handler` as the periodic job `name`, which runs every `interval`, each run
    /// for at most `time_limit` (PLATFORM-015).
    pub fn periodic<F, Fut>(
        &mut self,
        name: &'static str,
        interval: Duration,
        time_limit: Duration,
        handler: F,
    ) -> Result<(), Duplicate>
    where
        F: Fn(JobContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<(), Internal>> + Send + 'static,
    {
        if self.periodic.contains_key(name) {
            return Err(Duplicate(name));
        }
        let handler = Arc::new(handler);
        let run: PeriodicRun = Arc::new(move |context| Box::pin(handler(context)));
        self.periodic.insert(
            name,
            Periodic {
                name,
                interval,
                time_limit,
                run,
            },
        );
        Ok(())
    }

    /// Runs the dispatcher and the scheduler on `database` until `stopping` turns true, then
    /// the runs in flight until `grace` has passed, and then gives up a claim, or the insert of
    /// the schedules, that the database hasn't answered, and cancels the runs still going, and
    /// releases each but one that panics as it is cancelled, waiting at most 2 seconds for the
    /// releases (PLATFORM-018). `serve` gives it the time it gives the requests in flight.
    pub async fn run(
        self,
        database: Database,
        clock: SharedClock,
        stopping: watch::Receiver<bool>,
        grace: Duration,
    ) {
        let delay = tokio::spawn(watch_delay(
            database.clone(),
            clock.clone(),
            stopping.clone(),
            |_| {},
        ));
        let deadline = deadline(clock.clone(), stopping.clone(), grace);
        let queued: Arc<HashMap<_, _>> = Arc::new(self.queued);
        let periodic: Arc<HashMap<_, _>> = Arc::new(self.periodic);
        tokio::join!(
            dispatcher::dispatch(
                queued,
                database.clone(),
                clock.clone(),
                stopping.clone(),
                deadline.clone(),
            ),
            scheduler::schedule(periodic, database, clock, stopping, deadline),
        );
        delay.abort();
    }

    /// Runs every queued job that is runnable now, one at a time, until none is, and returns how
    /// many runs it made: how a test, or the seed, which runs no dispatcher, runs the jobs its
    /// requests enqueued, without waiting for a dispatcher's poll (the system spec's Seed).
    pub async fn run_pending(&self, database: &Database, clock: &SharedClock) -> usize {
        let kinds: Vec<String> = self.queued.keys().map(|kind| (*kind).to_owned()).collect();
        let mut runs = 0;
        loop {
            let claimed = match database.claim_jobs(&kinds, 1).await {
                Ok(claimed) => claimed,
                Err(error) => {
                    tracing::warn!(
                        { names::EXCEPTION_MESSAGE } = crate::errors::chain(&error),
                        "can't claim jobs"
                    );
                    return runs;
                }
            };
            let Some(job) = claimed.into_iter().next() else {
                return runs;
            };
            let Some(queued) = self.queued.get(job.kind.as_str()).cloned() else {
                return runs;
            };
            dispatcher::run_job(queued, job, database.clone(), clock.clone()).await;
            runs += 1;
        }
    }

    /// The interval of the periodic job `name` and the time limit of each of its runs, as its
    /// registration gave them, or none when no periodic job has the name: a test's way to prove
    /// when the scheduler runs it (PLATFORM-015).
    #[cfg(feature = "test-support")]
    pub fn schedule(&self, name: &str) -> Option<(Duration, Duration)> {
        self.periodic
            .get(name)
            .map(|job| (job.interval, job.time_limit))
    }

    /// Runs the periodic job `name` once, now, outside its schedule: a test's way to prove what
    /// a periodic job does, apart from when the scheduler runs it.
    #[cfg(feature = "test-support")]
    pub async fn run_periodic(&self, name: &str) -> Result<(), Internal> {
        let job = self
            .periodic
            .get(name)
            .ok_or_else(|| Internal::new("no periodic job has the name"))?;
        (job.run)(JobContext::for_tests()).await
    }
}

/// The failure of a job of a kind that `Jobs::queued_email` registered whose `may_send` is false,
/// which the dead letter keeps and its line names (PLATFORM-114).
const NO_PROOF: &str = "the job's enqueue took no proof that its email may be sent: a job whose \
                         run sends an email is enqueued through enqueue_email";

/// `payload` as a `J`, or a failure that no attempt changes, since every attempt would read it the
/// same way. The decoding error's text may quote the payload, so the failure names none.
fn decode<J: DeserializeOwned>(payload: serde_json::Value) -> Result<J, JobFailure> {
    serde_json::from_value(payload)
        .map_err(|_| JobFailure::Permanent(Internal::new("the payload doesn't read as its kind")))
}

/// How a run ended (PLATFORM-020).
#[derive(Clone, Copy, Debug)]
enum Outcome {
    Succeeded,
    Retried,
    DeadLettered,
    Failed,
    Released,
}

impl Outcome {
    fn label(self) -> &'static str {
        match self {
            Self::Succeeded => "succeeded",
            Self::Retried => "retried",
            Self::DeadLettered => "dead_lettered",
            Self::Failed => "failed",
            Self::Released => "released",
        }
    }
}

/// Counts a run of the job `kind` that ended as `outcome`, when `recorded`: when the job queue's
/// statement that records the outcome found its row under the run's claim, which it doesn't for
/// a stale run, whose job was claimed again once its lease ran out, nor for a run whose job a
/// deletion removed meanwhile (PLATFORM-020).
fn count(kind: &'static str, outcome: Outcome, recorded: bool) {
    if recorded {
        RUNS.add(1, [kind.into(), outcome.label().into()]);
    }
}

/// Gives the span of the run that the caller runs in, its job's span, an error status, as a 5xx
/// gives a request's, which the collector's sampling reads (PLATFORM-020, OBS-08).
fn failed() {
    tracing::Span::current().record(names::OTEL_STATUS_CODE, "error");
}

/// Waits for `release`, the releases of the claims that `Runs::drain` returns, for at most
/// [`RELEASE_WITHIN`] on `clock`, and then drops it, since a statement's own waits bound no
/// database that stops answering (ADR-0226). A claim whose release hasn't ended is then left as a
/// replica that crashed leaves its claims: its lease runs out, unless the database still carries
/// out the release that it was sent (PLATFORM-018).
async fn release_within(clock: &SharedClock, release: impl Future<Output = ()>) {
    tokio::select! {
        () = release => {}
        () = clock.sleep(RELEASE_WITHIN) => tracing::warn!(
            "stopped waiting for the releases of cancelled jobs after 2 seconds"
        ),
    }
}

/// Waits for `statement`, the dispatcher's claim, or the scheduler's insert of the schedules or
/// its claim, until `deadline` passes, and then drops it and gives `None`, as [`release_within`]
/// drops the releases, since a statement's own waits bound no database that stops answering
/// (ADR-0226): a claim that the database still carries out leaves the jobs it took to their leases,
/// as a replica that crashed leaves its claims (PLATFORM-018).
async fn before<T>(
    deadline: &watch::Receiver<bool>,
    statement: impl Future<Output = T>,
) -> Option<T> {
    let mut passed = deadline.clone();
    tokio::select! {
        done = statement => Some(done),
        // The deadline's sender drops only once it has passed.
        _ = passed.wait_for(|passed| *passed) => None,
    }
}

/// Renews the lease of a run every [`RENEWAL`], for as long as the run lasts. A renewal that
/// fails is logged, and the next one tries again; the lease outlasts two that fail.
async fn renew_every<F, Fut>(clock: &SharedClock, renew: F) -> std::convert::Infallible
where
    F: Fn() -> Fut,
    Fut: Future<Output = Result<(), Internal>>,
{
    loop {
        clock.sleep(RENEWAL).await;
        if let Err(error) = renew().await {
            tracing::warn!(
                { names::EXCEPTION_MESSAGE } = crate::errors::chain(&error),
                "can't renew a job's lease"
            );
        }
    }
}

/// The one deadline of the runs in flight: it passes `grace` after `stopping` turns true, or
/// after its sender drops, for the dispatcher and the scheduler alike.
fn deadline(
    clock: SharedClock,
    mut stopping: watch::Receiver<bool>,
    grace: Duration,
) -> watch::Receiver<bool> {
    let (passed, deadline) = watch::channel(false);
    tokio::spawn(async move {
        // Whether the signal arrived or its sender dropped, the jobs stop, and the grace starts.
        if let Err(closed) = stopping.wait_for(|stopping| *stopping).await {
            crate::errors::ignore(&closed, "stop_signal_closed");
        }
        clock.sleep(grace).await;
        passed.send_replace(true);
    });
    deadline
}

/// Records how long the longest-waiting job of any kind that no lease holds has waited, every
/// [`DELAY_EVERY`], until `stopping` turns true, and gives `recorded` each number of seconds that
/// it records: a test's way to read its own watcher's records
/// (`telemetry::testing::watch_job_delay`).
pub(crate) async fn watch_delay(
    database: Database,
    clock: SharedClock,
    mut stopping: watch::Receiver<bool>,
    recorded: impl Fn(u64) + Send,
) {
    while !*stopping.borrow() {
        match database.job_delay().await {
            Ok(delay) => {
                DELAY.set(delay.as_secs(), []);
                recorded(delay.as_secs());
            }
            Err(error) => tracing::warn!(
                { names::EXCEPTION_MESSAGE } = crate::errors::chain(&error),
                "can't read how long jobs wait"
            ),
        }
        tokio::select! {
            () = clock.sleep(DELAY_EVERY) => {}
            changed = stopping.changed() => if changed.is_err() { return },
        }
    }
}
