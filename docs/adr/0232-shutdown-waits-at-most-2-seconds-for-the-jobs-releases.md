# ADR-0232: Shutdown waits at most 2 seconds for the jobs' releases

## Context

On a shutdown signal, the instance drains its requests up to a deadline, cancels the jobs still running and releases their claims, then flushes its telemetry, and the whole sequence fits inside the container's grace period (OPS-06). The dispatcher and the scheduler each waited for their releases without a bound. A statement's own waits bound no database that stops answering (ADR-0226), so such a database could hold the releases until the grace period ended, and the kill would cut the flush of the telemetry.

The alternative was to wait for the releases without a bound, so that every release that the database could still carry out ends.

## Decision

At shutdown, the dispatcher and the scheduler each wait at most 2 seconds, on the API's clock, for the releases of the claims that the drain's deadline cancelled. A claim whose release hasn't ended then is left as a replica that crashes leaves its claims, and its lease runs out, unless the database still carries out the release, so its job runs again and none is lost (PLATFORM-018, the platform spec's "The job queue").

The reference deployment's grace period of 90 seconds holds the 5 seconds of its shutdown delay, the 70 of the drain, the 2 of the releases and the 9 that the flush of telemetry may take.

## Consequences

- The telemetry is flushed before the kill, also when the database has stopped answering.
- A job whose release didn't end in time runs again at the latest once its lease has run out, where a released one runs again at once.
- A deployment's grace period has to cover the 2 seconds beside the delay, the drain and the flush ([deploy.md](../operations/deploy.md)).

## Status

Accepted.
