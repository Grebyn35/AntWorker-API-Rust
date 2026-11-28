# ADR-0180: A replica's budget of clients' telemetry defaults to four times a user's

## Context

A user's clients send at most a user's budget of bytes a minute, and each replica forwards at most a replica's budget, for every user together (ADR-0176). The replica's budget bounds what Tempo and Loki take in of the clients' spans and log records, which they keep for 14 days (ADR-0178). A window of a replica's budget can hold two of one user's windows, each of which starts with the user's first batch after the last one ended (PLATFORM-055), so one user's clients count at most twice the user's budget in one window of a replica's. The question was the replica's default.

Two alternatives lost:

- A replica's budget equal to a user's. One user who sent a full budget would have every other user's batches on that replica refused until its window ended.
- A larger multiple, whose bound the disk of a small server's stores doesn't hold for the 14 days that they keep it.

## Decision

By default, a user's budget is 1,048,576 bytes a minute, the largest batch, and a replica's is four times a user's, whatever a user's is set to, and 1,073,741,824 bytes at most (CLIENT_TELEMETRY-008). A deployment that raises a user's budget alone so raises the replica's with it (client_telemetry spec, "The budgets").

## Consequences

- At the defaults, no one user's batches fill a replica's budget, while those of four users who each send all that one may send do.
- At the default, a replica forwards at most about 6 gigabytes a day, before the stores compress what they keep of it, which observability.md works out under "What the clients' telemetry adds".
- A deployment raises a replica's budget with the users whose clients send, and with the disk of Tempo and Loki.
- A replica's budget that a setting puts at twice a user's or below is one that a single user's clients can fill, which a deployment may choose, to bound what its stores take in before all else.

## Status

Accepted.
