# ADR-0280: A client counts from each answer's `Date`

## Context

A session's answer gives when its access token expires, `access_token_expires_at`, and its refresh token and the session itself (AUTH-016), as timestamps that the database's clock gave, which also decides when each expires (DATA-03). A client that refreshes its session before the access token expires has to count the token's life from something, and a device's own clock may be wrong by any amount. The client's issue that found it (#98, its third point) asks for the API's time beside a session, or the tokens' lifetimes in seconds. The other timestamps of the API, such as when an export expires, which a client shows as a time from now, have the same need.

HTTP asks an origin server that has a clock to send `Date`, the time at which it answered, to the second (RFC 9110, §6.6.1). The API's HTTP server, hyper, sends it on every response, and a run of the deployment's Caddy, at the version that its Compose file pins, showed that the proxy passes on the `Date` of a replica's answer as it came, and sends one of its own with the 503 that it answers while no replica can (OPS-05). The document listed no `Date`.

The alternatives were:

- **Lifetimes in seconds beside the timestamps**, as OAuth 2.0's `expires_in` (RFC 6749, §5.1), counted by the database's clock that ends each token. Each timestamp that a client counts from would need a field of its own, which every answer that holds it would carry for good within `/v1` (API-18), and the timestamps of the other resources would still have no clock to count from.
- **The device's clock**, which may be wrong by any amount, so a client would refresh too late, or at every request.

## Decision

Every response of the API's HTTP server carries `Date`, as does the proxy's 503 while no replica can answer, and the document lists it on each response of each operation, and of the router's own problems. `Date` isn't one of the headers that a browser always lets a script read, so the layer of cross-origin resource sharing (CORS) exposes it on each response but a preflight's that gives a web client of a listed origin its headers (PLATFORM-058). A client counts the time left until a timestamp of a response from the response's `Date`, rather than from its own clock: until `access_token_expires_at`, so it refreshes ahead of time, and until an export's `expires_at` alike (PLATFORM-115).

## Consequences

- A client places each timestamp of an answer on the time of day of the host that answered, with nothing added to any answer's body.
- `Date` holds the time of day of the replica's host, and a session's expiry the database's clock, which differ where the database runs on another host by what keeps the two in time. A client that refreshes too late for that gets `request.access_token_expired`, and refreshes then (AUTH-009).
- `Date` holds whole seconds, so a client refreshes ahead of time by more than a second.
- An integration test calls the router in process, past the HTTP server, so its responses carry no `Date`: the test support's check of the headers that the document lists leaves `Date` out, and PLATFORM-115's test reads it over a connection.

## Status

Proposed.
