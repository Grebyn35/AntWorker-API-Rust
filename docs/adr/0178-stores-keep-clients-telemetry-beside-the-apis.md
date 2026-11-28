# ADR-0178: The stores keep clients' telemetry beside the API's own, as long

## Context

The collector passes the spans and the log records of users' clients to the stores that hold the API's own telemetry, or to the managed backend (ADR-0177). The question was whether the self-hosted stores keep them apart, and for less time than the API's.

The alternative was a tenant of Loki's and of Tempo's for the clients, kept for 3 days, with ingestion limits of its own. It lost:

- A managed backend (ADR-0042) has no tenant to give, so a deployment would keep its clients' telemetry differently with one than with the self-hosted stack.
- A request that a client sends with a `traceparent` of its own trace continues that trace (PLATFORM-041), and a trace would hold its client's spans in one tenant and the API's in another.
- The telemetry proxy's budgets bound what the clients send, whichever store takes it (ADR-0176), so no tenant's limits need to.

## Decision

The stores keep the spans and the log records of users' clients beside the API's own, and as long, 14 days in Loki and in Tempo, with no tenant of the clients' own (observability, "How telemetry flows").

## Consequences

- A trace that starts in a client holds the client's spans, and the API's when the tail sampling kept them, and one query shows the client's log lines of the trace beside the API's.
- A deployment keeps its clients' telemetry with the API's, in the self-hosted stack as in a managed backend.
- Tempo's and Loki's disk holds 14 days of the clients' spans and log records, which the budgets bound, as observability.md works out under "What the clients' telemetry adds".

## Status

Accepted.
