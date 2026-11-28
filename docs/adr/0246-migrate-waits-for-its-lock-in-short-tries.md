# ADR-0246: `migrate` waits for its lock in tries shorter than a deadlock check

## Context

`migrate` takes an advisory lock on the database, so concurrent runs apply each migration once (PLATFORM-004), and it builds an index of a `-- no-transaction` migration with `CREATE INDEX CONCURRENTLY` (PLATFORM-005). A run that waits for the lock holds a snapshot while it waits, and a build with `CONCURRENTLY`, in the run that holds the lock, waits for that snapshot. In a run of the pinned Postgres, two runs at once over a table and then such a build of its index each waited for the other, until Postgres failed one of them with a deadlock (40P01).

Two alternatives lost. A lock that the API tried itself, with pauses on its own clock, would need the key of the lock that sqlx's migrator takes, which sqlx doesn't make public. A behavior that let one of two runs at once fail would give up what PLATFORM-004 guarantees.

## Decision

`migrate` waits for the lock that sqlx's migrator takes in tries, each under a `lock_timeout` of at most half of the server's `deadlock_timeout`, the time that a wait lasts before Postgres looks for a deadlock, and at least a millisecond, then sets the session's `lock_timeout` back to its default (the platform spec's Design of migrations). A wait that ends otherwise than by a try's `lock_timeout`, such as by a cancellation, fails `migrate` (PLATFORM-004).

## Consequences

- Where `deadlock_timeout` is more than a millisecond, a try ends before Postgres would look for a deadlock, so two runs at once both end well. Where it is a millisecond, a try lasts as long, and the deadlock stays possible.
- The lock is still the one that sqlx's migrator takes, and no migration changes.
- A run that waits sends the database a try each time the last one ends, rather than one statement that waits.

## Status

Accepted.
