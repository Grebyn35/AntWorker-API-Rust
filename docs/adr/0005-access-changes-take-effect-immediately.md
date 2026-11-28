# ADR-0005: Access changes take effect immediately

## Context

A user keeps streams of server-sent events (SSE) open for as long as their client runs. When a session ends, an account is deleted, or a membership ends or changes its role, a stream that was authorized only as it opened goes on delivering what its user may no longer see, and a replay after a reconnect can deliver a workspace's events from before its user joined. A session that slides on each refresh, with no limit, never ends while its client is in use, and a sign-in that replaces a device's session without the steps of a sign-out leaves that session's effects behind.

The alternative was to authorize a stream only as it opens and let it run until its client reconnects. It is simpler, but lost access then lasts as long as a connection does.

## Decision

- An access change closes the affected open streams as soon as it commits: a session's end, a user's deletion, and a membership that starts, ends or changes its role (SEC-06, PLATFORM-031). The signals that tell each instance of a change are those of ADR-0035, and a re-check every `STREAM_RECHECK_SECONDS` bounds how long a missed signal leaves a stream open (PLATFORM-031).
- A request that an access token authenticates reads its session by the token's hash, with no cache, so a session that ends refuses its token at once, as the auth spec's "Verifying access tokens" says, while a request that it authenticated before its end completes (SEC-06, AUTH-009).
- A workspace event reaches a stream, delivered or replayed, only when its caller's membership committed before the event, or in the event's own transaction (SEC-19, PLATFORM-029).
- A session slides on refresh, within an absolute lifetime that no refresh extends (SEC-06, AUTH-007, AUTH-010).
- A sign-in that carries a device ID that already has a session for its user ends that session through the full sign-out path, in the same unit of work (AUTH-008).

## Consequences

- Lost access ends at once, or within the re-check interval when a signal is missed.
- Each change of a membership closes every stream of its user that read their memberships before it committed, whichever workspace the change is in, and their clients reconnect, so every change of access takes the path of a reconnect and its replay (PLATFORM-031).
- Every request that an access token authenticates costs a read of its session, which `just load-test me` measures.
- A client signs its user in again once a session reaches its absolute lifetime.

## Status

Accepted.
