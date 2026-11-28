# ADR-0012: Idempotency keys

## Context

A client that sends a create and loses the connection can't tell whether the create committed. Retrying it blindly creates the resource twice, and not retrying loses it. An `Idempotency-Key` lets the server recognize the retry, but only if the key's record agrees with what committed, a key can't be replayed with another request, and a record can't outlive its window because a sweep is late.

The alternatives were a key on every `POST`, the routes that issue tokens among them, and a record kept apart from the operation's transaction. A replay of a sign-in would then answer the stored tokens of the first one, and a record written apart from its change could exist for a change that rolled back, or be missing for one that committed.

## Decision

- `POST` routes that their module's spec marks idempotent take `Idempotency-Key`, as the IETF draft defines it, and the routes of `auth` that issue tokens never take one (API-12).
- A key belongs to its authenticated user, across their sessions, and is compared exactly as sent (PLATFORM-037, the platform spec's "Idempotency").
- The fingerprint covers the method, the path, the query and a digest of the body. The same key with the same fingerprint answers the stored result of the first request, another fingerprint answers 422, and a key whose first request is still running answers 409 (API-12, PLATFORM-036).
- On an upload route, the fingerprint covers the `Content-Disposition` too (API-12). <!-- part: files -->
- The record is written by the operation's own unit of work, so a committed operation always has its result, and one that rolled back has none (PLATFORM-036).
- A record older than 24 hours counts as absent when it is read, whatever the sweep that deletes it has done (PLATFORM-036, PLATFORM-019).
- An oversized body gets the 413 problem before it is buffered (API-08).

## Consequences

- A client retries a keyed request safely, even from another session of the same user: within 24 hours, a retry never repeats a committed change.
- A keyed operation costs a row in its own transaction, and its stored result is data that the next release reads back, so its type only grows by fields that may be absent (DATA-10).
- A retry after 24 hours runs as a new request.
- A request to a route that issues tokens runs again when it is retried.

## Status

Accepted.
