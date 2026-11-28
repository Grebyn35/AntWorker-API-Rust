# ADR-0179: A client's metrics are series of every installation together

## Context

A user's clients measure what they do, such as how long their requests take, and send those metrics through the telemetry proxy, as they send their spans and their log records (ADR-0175). Every installation of a client sends its own points, and a client chooses the attributes and the values that it sends, so what the stores hold of the metrics needs a bound that doesn't grow with the installations, or with what a client writes. A client reports its numbers itself.

The alternatives:

- A series for each installation, one more in Prometheus for each installation and each of its metrics, with the installation's ID as a label, which OBS-11 keeps out of the API's own metrics.
- An attribute's values as a client sends them, each one more series, under a limit on the series alone, which the first client to fill it would keep every other from.
- Metrics that the collector derives from the clients' spans, which count nothing that a client measures outside a span.
- Several metrics of the template's own naming, with the API's routes as an attribute's values, where OpenTelemetry's conventions name one metric that counts a client's requests, their failures and their durations.
- Alerts that read a client's series, where one user's client could raise an alert, or keep one from firing.

## Decision

- `POST /v1/users/me/telemetry/metrics` takes the protocol's request as the routes of spans and of log records do (CLIENT_TELEMETRY-004).
- The collector keeps the metrics that its `clients.yaml` lists, each with the attributes and the values that the file lists for it, from points that hold what a client measured since its last one, sets each point's time to the moment it takes it, and adds every installation's points into one series for each set of those values (CLIENT_TELEMETRY-014, CLIENT_TELEMETRY-015).
- It serves the series for Prometheus to scrape; with a managed backend, it scrapes them from itself, and sends them to the backend (CLIENT_TELEMETRY-016; observability, "A managed backend").
- The template lists `http.client.request.duration`, the metric that OpenTelemetry's conventions define for a client's HTTP requests, by the response's status or, without one, by `error.type`.
- No alert reads a client's series: they inform, on the dashboard of clients' telemetry (client_telemetry spec, "The clients' metrics").

## Consequences

- The series that the clients can make are those that the lists allow, however many installations send them.
- A series tells how every installation of a client fares together, and nothing of one installation.
- A fork lists the metrics of its clients, each attribute with the values it can take, a counter of a client's own, such as its retries, among them.
- A client's numbers can neither raise an alert nor keep one from firing.

## Status

Accepted.
