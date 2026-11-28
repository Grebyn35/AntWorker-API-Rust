# ADR-0056: Without telemetry, the proxy's 503 leads to its line in `just logs`

## Context

The proxy's 503, while no replica can answer, carries a trace ID that leads to the proxy's span and log line (ADR-0053). With `TELEMETRY=off`, the telemetry goes nowhere but the containers' output. Caddy writes a site's lines through one logger, to the file that the collector reads, and `just logs` didn't show that file: the trace ID led to a line that only a command run on the server would find.

The alternative was to leave the line there, so that without telemetry the trace-ID guarantee (ADR-0010) would rest on a step that no task takes.

## Decision

Without telemetry, the guarantee holds for the proxy's 503 through `just logs`, which shows the services' last log lines, with the proxy's lines of the requests it answered itself, read from the file that the collector reads, and follows them on request (OPS-05, OPS-19).

## Consequences

- Without telemetry, an operator finds the line of a 503 by its trace ID through a task, with no shell on the server.
- `just logs` shows the file's last lines, so the line of an older 503 may no longer be among them.
- The end-to-end test of OPS-05 finds the line in `just logs` without telemetry.

## Status

Accepted.
