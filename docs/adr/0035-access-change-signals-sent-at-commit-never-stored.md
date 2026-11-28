# ADR-0035: Access-change signals, sent at commit and never stored

## Context

When a session ends, a membership is removed, a role changes or an account is deleted, the open streams of server-sent events (SSE) of whoever lost access must stop delivering what they may no longer see. Those streams are held by the hubs of many replicas, each of which must learn of the change, only if the change commits, and before it delivers anything that committed after it. Erasing a user must not remove what closes their streams, and a signal can still be missed, as when a replica's connection to the database breaks.

Two alternatives were set aside:

- Storing each access change briefly, in a table without foreign keys that the hubs read, which a user's erasure would leave: it adds rows that a sweep must delete, and that record who lost access to what, where a notification carries the same IDs at the commit and leaves nothing behind.
- Re-checking every stream on a timer alone: every stream would outlive its lost access by up to the interval.

## Decision

- An access change sends a signal on `access_changed`, with Postgres's `pg_notify`, inside the change's transaction, so Postgres delivers it only once the change commits. The signal holds only IDs, and is never stored ([platform spec](../spec/platform.md#events-and-the-real-time-hub)).
- `auth` sends one when a session ends, and `access` when a membership is added or removed, or its role changes (AUTH-013, ACCESS-006).
- Each replica's hub closes the affected streams before it delivers any event committed after the change, and each client's reconnect reads its memberships as they then stand (PLATFORM-031).
- Every `STREAM_RECHECK_SECONDS`, 60 by default, the hub also closes each stream whose session has stopped lasting, or whose caller's memberships differ from those it opened with (PLATFORM-031, SEC-06).
- Once a hub listens again after its connection was lost, it closes every stream, since it can't know which signals it missed (PLATFORM-033).

## Consequences

- Lost access ends at once, or within the re-check interval in the worst case (SEC-06).
- The hub closes a stream rather than filter it again, so every change of access takes the one path of a reconnect, whose replay sends what the closed stream didn't.
- A change that affects a user's streams makes each client reconnect, which costs each one a request and a replay.
- No row holds a signal, so a user's erasure has none to erase.

## Status

Accepted.
