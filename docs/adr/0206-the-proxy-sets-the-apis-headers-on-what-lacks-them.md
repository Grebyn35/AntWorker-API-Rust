# ADR-0206: The proxy sets the API's security headers on a response that lacks them

## Context

The API's router sets four security headers on every response that it answers (SEC-12). A request that a replica's own HTTP server refuses before the router, such as one with more headers than the server takes, or bytes that are no request, gets that server's answer instead (PLATFORM-099), which carries none of the four, and no setting of that server changes it.

The alternative was to leave such an answer without them, and to count the requirements of the security bar that ask for a header on every response among those that the bar leaves out (ADR-0198).

## Decision

At the API's address, the proxy sets each of the four headers that the API's router sets on every response, on a response that lacks it, so that what a replica's own HTTP server answers to a request that it refuses before the router carries them once it has passed the proxy (SEC-12).

## Consequences

- At the API's address, an answer that a replica gives carries the four headers, whether the router or the replica's own server answered.
- A header that a response carries already, with a value of its own, keeps that value.
- What Caddy's own server refuses before a site handles a request still gets that server's answer, without the headers, since no setting of a site reaches it (SEC-12).

## Status

Accepted.
