# ADR-0041: A latency spike leads to kept slow traces, not exemplars

## Context

A latency spike should lead to the requests behind it (OBS-08). The usual link is an exemplar: the trace ID of a request, which a data point of a latency histogram carries. OpenTelemetry's Rust software development kit (SDK) records none: version 0.33.1 of `opentelemetry_sdk`, the one that `Cargo.lock` holds, builds every data point with an empty list of exemplars.

The alternative was to wait for exemplars, as a known gap with no step of the build to close it. Exemplars alone would also mostly point at traces that the collector's tail sampling had dropped.

## Decision

The collector's tail sampling keeps every trace slower than the latency objective, and the dashboard of request latency lists the kept traces slower than the objective in the time range it shows, as many as its limit holds, each leading to its trace (OBS-08). `check-telemetry-config` checks that the sampling policies, the alert rules and the dashboards hold the same objective (OBS-08).

## Consequences

- Each slow request that the list shows has a kept trace, where an exemplar could have named a dropped one.
- A spike of more slow requests than the list's limit shows some of them, not all.
- The link starts from the dashboard's list, not from a point of a histogram, and needs nothing of the SDK.
- The collector keeps every slow trace, beyond the configured share of the rest.

## Status

Accepted.
