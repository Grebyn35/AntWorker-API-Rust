# ADR-0019: Observability designed from an operator's questions

## Context

An operator of the API must be able to tell whether it is up, which routes are slow or failing and since when, why one request failed, whether a dependency or the background jobs are degrading, whether events reach clients, and whether the telemetry itself is losing data. A stack built one tool, one dashboard or one alert at a time collects panels and alerts that answer no question, metrics that nothing reads, and dashboards that drift from the code once someone edits them in the dashboard tool.

The alternative was to start from the tools: run a collector and a dashboard tool, and add a panel or an alert whenever one is wanted. It is quicker at first, but nothing ties a panel to a purpose, and nothing finds a dashboard that names a metric the code doesn't record.

## Decision

The stack is designed from the operator's questions, which [observability.md](../operations/observability.md#the-questions-it-answers) lists, each with the dashboard that answers it:

- The API's metrics are declared once in code, with their names, units, descriptions and label names, but for those that its OpenTelemetry SDK counts itself, and the names of fields and labels come from one list, which takes OpenTelemetry's semantic conventions at a pinned version (OBS-05, OBS-11).
- The metric catalog is generated from the declarations, and from `deploy/observability/metrics.yaml`, which lists the metrics that other parts of the stack produce and those that the SDK counts itself, and CI fails when a dashboard or an alert uses a metric that neither gives, or when no dashboard or alert uses a declared one (OBS-12).
- Dashboards are files, read-only in Grafana. An overview links to one dashboard per area, and each panel's title is the question it answers (OBS-13).
- Alerts fire on symptoms, as burn rates against the service-level objectives, and on the causes that OBS-14 lists, and each has a runbook section and a test (OBS-14).
- Development and the reference deployment's self-hosted stack run the same services, configured once under `deploy/observability/`: the API exports its spans, logs and metrics to the OpenTelemetry Collector, which feeds Prometheus, Loki and Tempo, with Grafana and Alertmanager on top.

## Consequences

- Each panel and each alert answers a named question, and a metric that nothing reads fails CI instead of staying.
- Adding a metric means declaring it, and using it in a dashboard or an alert, in the same change.
- A dashboard changes only through its file, in a change that CI checks.
- The stack runs several services beside the API. In development they start only when asked for, with `just dev observe` (OPS-20).
- The telemetry is OpenTelemetry's, so a deployment can send it to a managed backend instead: Grafana Cloud imports the dashboards and the rules, and with another vendor a fork rebuilds them in that vendor's tools (architecture §9).

## Status

Accepted.
