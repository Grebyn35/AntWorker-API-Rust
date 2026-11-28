# ADR-0042: Self-hosted observability by default, a managed backend as an option

## Context

The observability stack is the OpenTelemetry Collector, Prometheus, Loki, Tempo, Grafana and Alertmanager (ADR-0019). In development, Grafana answers on the loopback address and opens without signing in, which is right on a laptop and unsafe on a server. A deployment needed a way for its operator to reach Grafana on a server, and a fork that would rather pay a vendor than run the stack needed to know whether it may.

The options were the self-hosted stack alone, the self-hosted stack with a path to a managed backend, and a managed backend first. A managed backend first would make every deployment depend on a vendor's account. The stack alone would leave each fork that chooses a vendor to build the path itself, and to place the tail sampling and the vendor's credentials.

## Decision

- The self-hosted stack is the default. Grafana answers on an HTTPS address of its own behind Caddy, and every viewer signs in (architecture, §9).
- A deployment may instead send its telemetry to a managed backend that accepts the OpenTelemetry Protocol (OTLP), through the setting `TELEMETRY`. The collector still runs beside the API, keeps its processors, tail sampling among them (OBS-08), and holds the backend's credentials, and the API's configuration is the same (observability.md, "A managed backend").
- Grafana Cloud is the worked example, into whose Grafana each deploy imports the dashboards and the alert rules (OBS-13, ADR-0052).
- A deploy runs only the services that its settings choose (OPS-14).

## Consequences

- The API's telemetry leaves it the same way whichever backend receives it.
- With a vendor other than Grafana Cloud, a fork rebuilds the dashboards and the alerts in the vendor's tools.
- A deployment with a managed backend runs no Prometheus, Loki, Tempo, Grafana or Alertmanager of its own.
- CI reaches no vendor's account: it sends to a stand-in backend.

## Status

Accepted.
