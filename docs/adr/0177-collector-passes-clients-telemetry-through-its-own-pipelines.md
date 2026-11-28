# ADR-0177: The collector passes clients' telemetry through pipelines of its own

## Context

The telemetry proxy forwards each batch of a consenting user's client to the deployment's collector, unparsed, so what a batch holds is the client's to choose: any service's name, any attributes of its resource, and as much as its budget lets it send (ADR-0175, ADR-0176). The collector decides what it keeps. The question was how the collector takes those batches beside the API's own telemetry, and what it keeps of them.

The alternatives:

- The pipelines of the API's own telemetry, whose tail sampling a client's spans would steer, and whose queues a client's flood would fill.
- Any service's name that a client sends, each a stream of Loki's, the API's own name among them.
- A setting that names one client, where a fork's clients are its own to list, in its repository.
- A tenant of Loki's and of Tempo's for the clients, which ADR-0178 decides against.

## Decision

- The collector takes the batches that the telemetry proxy forwards on a receiver of their own, and passes them through pipelines, a memory limiter and exporters of their own, to the stores that hold the API's telemetry, or to the managed backend (observability, "How telemetry flows" and "A managed backend").
- It keeps the telemetry of the services that its `clients.yaml` lists, `app-desktop` in the template, and drops that of every other resource, answering the batch as taken (CLIENT_TELEMETRY-012).
- Of the resource of a span or of a log record, it keeps its `service.name`, its `service.version` and, on spans, its `service.instance.id`, and nothing else that an SDK adds (CLIENT_TELEMETRY-011).
- It samples none of the clients' traces: the proxy's budgets bound what the clients send.

## Consequences

- Nothing that a client sends passes through a pipeline, or waits in a queue, of the API's telemetry, and as the collector's memory fills, it stops taking the clients' telemetry before the API's.
- No client's telemetry passes for the API's, and Loki labels its streams by the listed names alone.
- A store holds nothing that an SDK adds about the user's machine, such as its host's name (OBS-04).
- A fork lists each of its clients in `clients.yaml`, and a client that it doesn't list sends nothing that is kept.

## Status

Accepted.
