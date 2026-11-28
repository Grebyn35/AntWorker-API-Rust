# ADR-0013: Background jobs across instances

## Context

The work that a change leaves for later, such as an email, and the periodic work of maintenance, such as deleting expired rows, run beside the requests, on every instance of the API. Each job has to run, at least once, and a periodic one once per interval, however many instances run and whichever of them stops in the middle of a run. A lock with a time to live lets a run that outlasts it start a second time on another instance, and a run cut off at shutdown is lost when nothing gives its job back.

The alternatives were to run jobs on one instance, chosen by a setting that each deployment has to get right, and to let one instance per interval run every kind of job under a lock with a fixed time to live, which a long run outlives.

## Decision

- Each job is declared in its module's `jobs.rs`, or in its area of `platform`, and registered in the job registry, with a kind that starts with its module's name, or with `platform.`; its handler has the same effect run twice as once, but for an effect outside the API that a run can't take back, whose spec states what a repeat causes (OPS-09).
- Every replica of `serve` runs a dispatcher, and no setting turns it off. A queued job is claimed under a lease, which its replica renews while the job runs, so the queue's jobs spread over the replicas (PLATFORM-016, PLATFORM-017, the platform spec's "The job queue").
- A failing job retries with backoff, up to its kind's most attempts, unless its handler calls the failure permanent, and then moves to the dead-letter state (PLATFORM-014), which the alert `JobsDeadLettered` reports.
- A periodic job runs once per interval across all replicas, and a long run keeps its lease (PLATFORM-015).
- At shutdown, the runs still going at the drain's deadline are cancelled and released, so another replica runs them at once, but for the cases that PLATFORM-018 leaves to their leases, and a replica that stops without releasing its claims leaves them to their leases (OPS-06, PLATFORM-017, PLATFORM-018).

## Consequences

- Adding replicas adds capacity for jobs, with nothing to configure.
- A job runs again after a crash or a lost lease, so its handler repeats safely, or its spec states what a repeat causes, as an email that may arrive twice does.
- Nothing retries a dead letter: its remedy is the operation that caused it, done again, as the alert's runbook says.
- During a deploy, a job whose kind only the new release knows waits for the new release's replicas (PLATFORM-016).

## Status

Accepted.
