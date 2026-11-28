# ADR-0010: The trace-ID guarantee

## Context

When a request fails, the user reports what the API gave them, and the one thing that leads from that report to the cause is the request's trace ID. It leads nowhere when the response carried none, when an exporter that failed to build left every ID zero, when sampling dropped the trace, or when the log lines don't name it. Work that runs after the request, such as a job or the delivery of an event, has to lead back to the request that caused it too.

The alternative was to sample traces at the source, keeping a share of them. It costs less to send and to store, but it drops the traces of errors at the same rate as the rest, so a trace ID that a user reports often leads to no trace.

## Decision

The guarantee: any trace ID that the API returns leads to that request's logs, and to its trace whenever the request ended in an error, but for a failure that came after the collector's wait (OBS-08). What carries it:

- Every response but the health probes and the HTTP server's own refusals carries its trace context, and every problem its `trace_id` (API-16, API-07).
- The SDK samples every trace but the health probes', the collector's tail sampling keeps every trace of an error or of a slow request and a configured share of the rest, and logs are never sampled (OBS-08).
- A log line written inside a span carries its trace and span IDs (OBS-02).
- A job's row and an event's store the trace context that created them, and the span that runs the job or delivers the event links to it. Outbound requests send trace context only to the API's own infrastructure (OBS-07).
- With telemetry on, startup fails when an exporter can't be built (OBS-10).
- The user and workspace attributes on the API's spans come from the server's proofs, never from baggage that a client sends (OBS-09).

## Consequences

- A reported trace ID leads to its request's logs, and an error's to its trace but in the case below, without asking the user for anything more.
- Sending every span costs the collector the memory of each trace until its wait has passed, which sampling at the source would save, and keeping every log line costs storage.
- A failure that comes after the collector's wait leaves its log lines, and a trace only when the collector's decision at the wait kept it.
- A third party, such as a provider of sign-in, receives no trace context of the API's.

## Status

Accepted.
