# ADR-0190: A user holds one of a replica's turns at batches of telemetry at most

## Context

A replica reads at most 8 batches of telemetry at once. A batch takes one of those turns before its body comes, and holds it while the body comes, for up to its route group's timeout, so one user's slow bodies could hold every turn, and nobody else's batch would be read. Requirement 15.2.2 of the Application Security Verification Standard (ASVS) asks for documented defenses against a loss of availability from what is costly or slow.

The alternative was half the turns for a user, with which two accounts would hold them all.

## Decision

A user holds one of a replica's turns at batches of telemetry at most: their next batch waits for their earlier one's turn to end, holding none of the replica's turns meanwhile, and only then waits for one of them (PLATFORM-090).

## Consequences

- One user's slow bodies hold one turn, and the other users' batches go on.
- A user's batches on one replica are read one after another, never side by side.
- Whoever holds several accounts holds a turn for each, and each of their batches counts in its user's rate limit and in its address's, as the threat model says.

## Status

Accepted.
