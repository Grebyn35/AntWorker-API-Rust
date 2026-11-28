# ADR-0215: The HTTP server's own refusals stay bare

## Context

Several rules speak of every response, every error or every request: an error is a problem (API-07), a response carries its trace context (API-16), the request log writes a line for a request, and the IP limit's bucket counts it (PLATFORM-054). The HTTP server under the router, hyper, refuses some requests by itself before any layer of the router sees them, such as one that it can't read or one with more headers than it takes, and answers them with its own bare response. Only a broken client sends such a request, and the reference deployment's proxy itself refuses the ones that it can't read (SEC-12).

Two alternatives were considered, each built for those requests alone:
- Another HTTP server under the router.
- A parser of the API's own in front of this server.

## Decision

A request that the API's own HTTP server refuses before the router keeps that server's answer, a 400, a 431 or a 414 with no body, which the request log writes no line for and the IP limit's bucket doesn't count (PLATFORM-099). The statements of the rules and of the behaviors that speak of every response, every error or every request name the exception, as those of API-07, API-16, SEC-12 and OBS-06 do.

## Consequences

- Such a request gets no problem, no trace ID and no security headers, and leaves no line, no span and no count of the IP limit.
- A rule or a behavior written later that speaks of every request has to name the exception too.
- The API runs one HTTP server, and no parser of its own reads a request before it.

## Status

Accepted.
