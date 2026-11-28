# ADR-0243: Restoring the files' bytes records no audit entry

## Context

The audit records every change that a request, an enqueued job or an operator's subcommand makes to data a module owns (DATA-22). The subcommand `restore-files` writes back the bytes that the bucket held at a moment that the operator names, from the versions that the bucket keeps of its objects (FILES-028), and the rule didn't say whether it records entries. It writes each object back under its own key, changes no row, and connects to no database: no row tells it which objects to bring back.

The alternative was an entry for each object written back. That would need the subcommand to reach the database, whose loss may be what it recovers from.

## Decision

`restore-files` records no audit entry, and DATA-22 says so. The run logs how many objects it saw, wrote again and left (FILES-029).

## Consequences

- A restore of the bytes runs with the bucket's and the telemetry's settings alone, whatever state the database is in (the files spec's Restoring bytes).
- No workspace's log, and no user's, shows that a file's bytes came back. What shows a run is its log line, and the new version that each object written back becomes in the bucket.

## Status

Accepted.
