# ADR-0146: A sign-in takes its turn at hashing before its unit of work

## Context

A replica hashes one password at a time for each processor it may use, and more callers wait their turn (PLATFORM-060). A sign-in with a password, and a check of a signed-in user's password, verify a hash that only their unit of work reads, so they could take their turn once their unit of work had read the hash. But one that waited for its turn there would hold a connection of the pool, and a check its lock, for as long as it waited, so a burst of sign-ins could hold every connection while other requests waited for one.

`just load-test sign-ins` measured both on a replica with one processor. Either way it served 30 sign-ins a second, and at 40 the 99th percentile of the requests beside them was 899 ms with the turn inside the unit of work, and under 10 ms with the turn first, while the concurrency limit shed some of them either way.

## Decision

A sign-in with a password, and a check of a signed-in user's password, take their turn at CPU-heavy work before they open their unit of work, make every hash of theirs in it, and give it up before the unit of work writes (AUTH-093).

## Consequences

- One that waits for its turn holds no connection of the pool and no lock, so the requests that hash nothing are served meanwhile, and the replica sheds what exceeds its concurrency limit (OPS-07).
- The turn is idle while the unit of work reads the hash, the cost that this accepts.
- The turn goes before the writes, so the next sign-in hashes while this one writes.
- Whether the wait for a turn gets a limit of its own, so that sign-ins beyond what a replica hashes are refused before they fill the concurrency limit, stays one of the platform spec's open design questions.

## Status

Accepted.
