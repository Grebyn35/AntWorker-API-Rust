# ADR-0184: Plain HTTP at the API's address gets no answer

## Context

Requirement 4.1.2 of the Application Security Verification Standard (ASVS) asks that only the endpoints that people open in a browser redirect plain HTTP to HTTPS. Nobody opens the API's address in a browser: clients call it. After a redirect, a client that is configured to send its requests unencrypted goes on doing so: each request, with its credentials, crosses the network in plain text before its redirect.

The alternatives were:

- the redirect to HTTPS, as at Grafana's address, which keeps that fault;
- an error's status, which would be an error response that isn't a problem (API-07), or a problem with a code that every operation would have to list, for a port that serves none of them.

## Decision

The proxy answers plain HTTP at the API's address with nothing, and closes the connection, but for the two answers that OPS-17 names, each before the site handles the request: its own server's refusal of a request that it can't read, and its answer to its certificate authority's challenge. At Grafana's address, whose pages a browser opens, it answers plain HTTP with a redirect to HTTPS (OPS-17).

## Consequences

- A client that sends a request unencrypted fails at its first, before it has sent more of them in plain text.
- A browser that is sent to the API's address over plain HTTP shows no page.
- The proxy still obtains and renews its certificates through the challenge over plain HTTP.
- What the proxy answers on each address is a behavior of the reference deployment that the end-to-end tests check, not one of the API's code.

## Status

Accepted.
