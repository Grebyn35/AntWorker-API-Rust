# ADR-0097: A keyed operation's stored result is data the next release reads

## Context

An operation that takes an `Idempotency-Key` stores its result beside the key, and a retry with the same key answers that stored result rather than running again, for as long as the record lasts (API-12). A deploy runs both releases at once, so a retry may reach the other release than its first request did, and read a result that the first one's release wrote. The data rules already held a job's payload to that: the jobs that one release enqueues are data the next one reads (DATA-10).

The alternative was to have each release read results only as it writes them. A retry that a deploy sent to the other release would then fail as an internal error, until its record expired.

## Decision

A keyed operation's stored result is data the next release reads, for as long as its record lasts, as a job's payload is: its type keeps the fields that the previous release writes, and adds only fields that may be absent (DATA-10, and the platform spec's Idempotency).

## Consequences

- A retry that a deploy lets the other release answer still answers the first result.
- A result's type can't drop or rename a field in one release, or add one that must be present: such a change goes in steps over releases, as a migration's expand and contract do.
- DATA-10's Check names a test of a keyed creation's result without one of its fields, as a release that doesn't write the field gives it.

## Status

Accepted.
