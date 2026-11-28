# ADR-0205: The proxy gives no answer to a host that names neither address

## Context

The proxy serves two addresses, the API's and Grafana's, and every other request reaches it too, such as one for the server's own address or for a name that someone else pointed at the server. Caddy answers a host that no site names itself: over HTTPS with an empty 200, and in plain HTTP with a redirect to HTTPS. No site states either answer, neither carries the headers that the sites set, and the second is a redirect at an address that no browser opens, which ADR-0184 keeps from the API's address.

The alternatives were:

- Caddy's own answers, as above;
- a problem, the API's error response, which would be an answer of the API's under a name that isn't its own.

## Decision

The proxy gives no answer to a request that names neither of the deployment's addresses, over HTTPS or in plain HTTP: a site of the proxy's that takes every other host aborts it (SEC-14).

## Consequences

- A request under another name, or for the server's IP address, gets neither a page nor a redirect.
- No answer of the proxy's comes from Caddy's defaults for a host that no site names; what Caddy's own server refuses before a site handles a request still gets that server's answer (SEC-12).
- A client set up with a name that the deployment doesn't serve sees no answer at all, rather than an error that names its mistake.

## Status

Accepted.
