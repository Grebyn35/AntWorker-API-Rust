# ADR-0053: The proxy answers with the API's problem while no replica can

## Context

While no replica runs, as during a restore, Caddy waited, then answered 503 with an empty body: no problem response (API-07), and no trace ID, so the trace-ID guarantee (ADR-0010) failed for the requests that found the API down. The alternative was a trace ID in the proxy's answer alone. It would lead nowhere, since no span or log line would hold it, and so narrow the guarantee.

## Decision

The guarantee holds for the proxy's own answers:

- While no replica is ready, the proxy answers each request within two seconds with the 503 problem `request.unavailable` and `Retry-After`, and a health probe with a bare 503 (OPS-05).
- The proxy traces each request but the health probes (OBS-15), and the API's server span of a request is a child of the proxy's, so a trace starts at the proxy (OBS-06).
- The proxy logs each request that it answers itself, and, with telemetry, its spans and its lines reach the stores through the collector, with no field that holds personal data (OBS-04).
- The problem's trace ID leads to the proxy's span and log line of the request (OPS-05).

## Consequences

- A client gets the API's answer, with its code and `Retry-After`, even when no replica can give it.
- `request.unavailable` is one of the API's codes, which only the proxy answers, so the contract lists it with every operation's problems (platform spec, "Request pipeline").
- The collector keeps only the attributes of the proxy's spans that `platform::telemetry` lists (OBS-04).
- Without telemetry, the trace ID leads where ADR-0056 says.

## Status

Accepted.
