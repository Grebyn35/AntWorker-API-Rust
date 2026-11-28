# ADR-0011: Abuse controls and rate limiting

## Context

Every route can be called by anyone, as often as they like, unless something counts. Unbounded, a caller tries tokens or passwords without end, floods an address with the emails that a registration or a reset sends, or holds open streams until an instance runs out of room. A limit counts each request under its client's address, so an address that the client chooses, such as one taken from any `X-Forwarded-For`, lets a client escape its limit and record a false address in the audit log.

The alternatives were a limit that counts a request only after authentication, which leaves invalid tokens unthrottled while each costs a read of the database, and one bucket that every route shares, so that a client's ordinary traffic spends the budget of its sign-ins.

## Decision

- An IP limit counts every request before authentication, the health probes and the requests that PLATFORM-054 names aside, and a per-user limit counts each authenticated request after it (SEC-13, PLATFORM-054).
- Each action that checks a password or a verification code, or sends an email, has a limit of its own, and every check of a signed-in user's current password shares one bucket of that user's (SEC-13, AUTH-022).
- A user holds at most 10 open streams on each replica (REALTIME-006).
- The client IP is taken from `X-Forwarded-For` only when the request comes from a configured trusted proxy (SEC-13, PLATFORM-053).
- A response other than a 5xx to a request that a limit counted carries the IETF draft's `RateLimit` and `RateLimit-Policy` headers, for the bucket that decided it, and a 429 also `Retry-After` (API-15, PLATFORM-056).
- The API sets its security headers on every response that its router answers, and the reverse proxy sets HTTP Strict Transport Security (HSTS) (SEC-12).
- A public download counts in a bucket of its own (PLATFORM-082), and a user's uploads count their bytes in a budget of a day (PLATFORM-093). <!-- part: files -->

## Consequences

- Brute force and floods are bounded per address and per account, and a token that isn't one is throttled like any other request.
- A deployment behind another proxy, such as a content delivery network, lists it among the trusted proxies, or every client counts under that proxy's address.
- A client that follows the headers waits as long as the bucket that refused it needs (PLATFORM-056).
- Every counted request costs a statement in the database that every replica shares, so the limits hold whichever replica serves a request.

## Status

Accepted.
