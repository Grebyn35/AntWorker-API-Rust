# ADR-0222: A failure after the collector's wait leaves its logs, not always a trace

## Context

The collector samples traces by their tail: it keeps every trace with an error status or a status of 400 or more, every trace slower than the latency objective, and a share of the rest (OBS-08). It decides a trace once its wait, 15 seconds in the reference deployment, has passed since the trace's first span arrived, and a span that arrives later takes that decision: in a run of the pinned collector, an error span that arrived after the wait was dropped with its trace. A request may last longer than the wait, and so may a job's run, so a failure that comes late may find its trace already dropped.

The alternative was a wait longer than the longest timeout of a route. The collector would hold several times the traces in memory, each trace would show more than a minute late, and a job's run could still outlast the wait.

## Decision

OBS-08 names what a trace longer than the collector's wait loses: a request or a job's run whose failure comes after the wait leaves a trace only when the decision kept it, and its log lines and its counts stay. Logs are never sampled.

## Consequences

- A trace ID that a user reports for a late failure leads to its log lines, and to its trace only when the decision kept it.
- In the reference deployment, the collector holds a trace's spans for 15 seconds before it decides, and a kept trace reaches its store no sooner.

## Status

Accepted.
