# ADR-0252: A failed job run's line follows the outcome that the queue recorded

## Context

The dispatcher wrote a failed run's line, the `ERROR` line "job dead-lettered" or the `WARN` line "job failed, and runs again later", before the job queue's statement said whether it found the job under the run's claim. So a stale run, whose job another replica had claimed, and a run whose job a deletion removed, wrote a line about a job that they didn't move, and when the statement itself failed, the `ERROR` line stood beside the warning that the outcome wasn't recorded. The runbook of the dead letters sends an operator from that `ERROR` line to a dead letter, and the count of runs already followed the statement (ADR-0244).

The alternative kept the lines in their place, worded to say only that the run failed, and a stale run would still have written a line that promised a retry, which it doesn't get.

## Decision

The dispatcher writes the line of a failed attempt, a stopped last attempt's included, once the statement that records its outcome has returned without an error (PLATFORM-020, the platform spec's Design of the job queue):
- "job dead-lettered" or "job failed, and runs again later" when the statement found the job under the run's claim;
- the `WARN` line "job failed after its run lost its claim, so the failure changes nothing" when it found none.

A failed attempt whose statement fails gets none of these lines, but the `WARN` line "can't record a job's outcome, so it runs again once its lease runs out".

## Consequences

- A line "job dead-lettered" names a job that the queue moved to the dead letters, so the runbook's step from the line to the dead letter holds.
- A stale run's failure still shows, in a line of its own.
- The periodic jobs' line of a failure, "periodic job failed, and runs again at its next interval", is written before its statement, as both of its clauses hold for a stale run too.

## Status

Accepted.
