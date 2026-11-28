# ADR-0238: At shutdown, claims that the database hasn't answered are given up

## Context

A shutdown runs in a fixed order that fits inside the container's grace period (OPS-06): the delay, the drain until its deadline, the cancellation of the jobs still running with the release of their claims, which ADR-0232 bounds, and the flush of the telemetry. The dispatcher's claim of jobs, and the scheduler's insert of its schedules and its claim of periodic jobs, were awaited without a bound, so a database that stopped answering could hold a shutdown past its grace period.

Two alternatives lost. A statement's own timeout runs in the database, so it bounds no database that stops answering. Giving the claim up at the shutdown signal would cut a claim that a database answering in time completes.

## Decision

A claim, or a scheduler's insert of the schedules, that the database hasn't answered by the drain's deadline is given up at it, on the API's clock, as the releases are given up once their bound passes (PLATFORM-018, ADR-0232). A job that such a claim took, if the database still carries the claim out, is claimed again once its lease runs out, as after a crash (PLATFORM-017). The platform spec's Design of the job queue, and of readiness and shutdown, says the same.

## Consequences

- A claim that the database doesn't answer ends at the drain's deadline, so it holds no shutdown past its grace period.
- No job is lost. The cost is a delay: a job that a given-up claim took waits for its lease to run out before a replica runs it.
- The bound is the API's own, so it holds whatever the database does, as a statement's timeout wouldn't.

## Status

Accepted.
