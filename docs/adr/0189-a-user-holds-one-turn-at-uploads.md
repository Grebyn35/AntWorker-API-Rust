# ADR-0189: A user holds one of a replica's turns at uploads at most

## Context

A replica reads at most 4 uploads' bodies at once. An upload takes one of those turns before its body comes, and holds it while the body comes, for up to its route's 60 seconds, so one user's slow bodies could hold every turn, and nobody else's upload would be read. Requirement 15.2.2 of the Application Security Verification Standard (ASVS) asks for documented defenses against a loss of availability from what is costly or slow.

The alternatives were:

- half the turns for a user, with which two accounts would hold them all;
- a least rate for a body, which would refuse a slow connection that the route's 60 seconds admit.

A client's parallel uploads share its one uplink, so serving them one after another costs it little.

## Decision

A user holds one of a replica's turns at uploads at most: their next upload waits for their earlier one's turn to end, holding none of the replica's turns meanwhile, and only then waits for one of them (PLATFORM-074).

## Consequences

- One user's slow bodies hold one turn, and the other users' uploads go on.
- A user's uploads on one replica are read one after another, never side by side.
- Whoever holds several accounts holds a turn for each, and each of their uploads counts in its user's rate limit and in its address's, as the threat model says.

## Status

Accepted.
