# ADR-0218: A database transaction has a span of its own inside another span

## Context

A trace shows where a request or a job's run spent its time only as far as its spans reach. Without a span of its own, a database transaction's time, and the wait for a pooled connection before it, shows only as time of the request's or the run's span. Module code opens no span: spans come only from `platform` and the binary's `main.rs` (OBS-06). A span without a parent starts a trace of its own.

Three alternatives were considered:
- A span for every transaction. Each claim of a dispatcher, and each load of the task of the hub, the part of a replica that delivers events to its streams, runs outside every span, so each would start a trace of one span.
- A span for each statement of a unit of work. A request may run tens, each by a module's own code on the unit of work's connection, where only `platform` opens spans.
- A span for a unit of work alone. A request's wait for a connection at its rate limit's count would still show as time of the request's own span.

## Decision

A database transaction that runs inside another span, as a request's or a job run's, has a span of its own there (OBS-06, PLATFORM-104):
- A unit of work's span, `transaction`, which begins before the wait for a pooled connection and lasts until the unit of work has committed or is dropped.
- A span for each statement that `platform` runs on the pool by itself, which commits at once, such as a rate limit's count.

A transaction outside every span has none.

## Consequences

- A trace shows how long each operation held its transaction, the wait for its connection included, and the time of a rate limit's count.
- The statements inside a unit of work show no span of their own, so a slow query shows as time of its transaction's span.
- The database work that runs outside every span, such as the hub's loads and a dispatcher's claims, shows in no trace.
- Each span costs the replica some CPU time on each request whose work makes one.

## Status

Accepted.
