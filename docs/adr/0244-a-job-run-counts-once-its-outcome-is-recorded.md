# ADR-0244: A job's run counts once the queue records its outcome

## Context

`platform.job_runs` counts each run of a job by kind and outcome, and the alert JobsDeadLettered raises a ticket for its series of dead letters. The statement that records a run's outcome writes by the run's claim, so a stale run, whose job another replica claimed once its lease ran out, changes nothing (PLATFORM-017), and nor does a run whose job a deletion removed meanwhile. That statement returned without an error in those cases too, and the run was counted, so a stale last attempt counted as `dead_lettered` while its job may have succeeded on another replica.

The alternative was a description of the metric that followed the code, under which such runs went on counting, the alert's series among them.

## Decision

A run is counted once the job queue's statement that records its outcome returns without an error, having found the job's row, or the periodic job's, under the run's claim, and only then (PLATFORM-020). A stale run, and a run whose job a deletion removed meanwhile, aren't counted.

## Consequences

- The count, and JobsDeadLettered with it, follow what the queue recorded: each dead letter that the count holds is one that the queue made.
- A stale run counts in no series of `platform.job_runs`.
- The lines that a failed run writes follow the same condition (ADR-0252).

## Status

Accepted.
