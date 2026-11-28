# ADR-0175: The telemetry proxy forwards a client's batches unparsed, and answers for itself

## Context

A user's client sends its spans and its log records to the deployment's collector, and should hold neither the collector's address nor a credential for it. The API so stands between them: the client sends each batch of the OpenTelemetry Protocol (OTLP) over HTTP to the API, with its user's session, and the API forwards what its user's consent allows. The question was what the API does with a batch, how it answers one, and what a deployment that forwards none tells its clients.

The alternatives:

- Relaying the collector's status, body and media type. The API's answers would be those of whichever collector a deployment runs, and its failures a second format of errors.
- A decoder of the protocol's messages in the API, which the collector already is.
- The protocol's `Status` message as the body of a failure, which API-07 excludes, and which an exporter doesn't need, since it acts on the status.
- A capability that stays `true` while the deployment forwards nothing, so that a client asks for a consent that it can't use, and every batch fails.
- A request limit of the proxy's own, beside the bucket that every request of a user counts in.
- Paths outside `/v1/users/me/`, though a batch is its caller's own.

## Decision

- The proxy makes the API the OTLP/HTTP endpoint of its users' clients, through routes under `/v1/users/me/telemetry/`, one for each signal, `traces` and `logs` among them (client_telemetry spec, "The proxy").
- A route takes the protocol's request, Protobuf or JSON, gzip or not, of at most 1,048,576 bytes as sent and once inflated (CLIENT_TELEMETRY-006). It forwards the body unparsed, inflated where it came as gzip, to the collector's receiver that `CLIENT_TELEMETRY_ENDPOINT` names, and answers the protocol's full success itself once the collector takes it (CLIENT_TELEMETRY-004).
- A failure is a problem, as every route's is, whose status carries the protocol's meaning: an exporter sends a batch again after a 429 or a 503 (CLIENT_TELEMETRY-009).
- The proxy forwards nothing of a user who doesn't consent (CLIENT_TELEMETRY-005).
- Without `CLIENT_TELEMETRY_ENDPOINT`, the routes answer 503 `request.feature_disabled`, and the capabilities' `client_telemetry` is `false`: a feature that a deployment turns off, as `email` is (CLIENT_TELEMETRY-010, system spec, "Capabilities").
- A batch counts in its user's bucket, as any request does (PLATFORM-054).

## Consequences

- The API's answers are the same whatever collector a deployment runs, and a batch that isn't the protocol's request is refused by the collector, which the API answers as a problem.
- The API holds no decoder of the protocol's messages, so the collector decides what it keeps of a batch.
- An exporter takes each route as the endpoint of its signal, since the paths aren't the protocol's under one base.
- A client asks its user for a consent, and sends telemetry, only where the deployment forwards it.

## Status

Accepted.
