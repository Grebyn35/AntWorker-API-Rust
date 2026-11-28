# ADR-0193: The stack's stores answer on a network that the replicas don't join

## Context

On a server, Prometheus, Loki, Tempo and Alertmanager ask no credential of what reaches them, and each answers Go's profiling endpoints beside its own API. While every container that sends telemetry, the replicas among them, reached the four, a replica that someone else controlled could read and delete logs, set a silence, and read each one's profiling endpoints. Requirements 13.2.2 and 16.4.2 of the Application Security Verification Standard (ASVS) ask for the least privilege between the components that communicate, and that logs be protected from unauthorized access and modification.

The collector, which reports the host's metrics, reads the host's filesystem mounted read-only, and nothing said what bounds what it reads there.

The alternative was a credential at each of the four, which would leave them on the replicas' network with the credential alone to guard them.

## Decision

- On a server, Prometheus, Loki, Tempo and Alertmanager answer on a network of their own, which only the collector and Grafana join beside them. The replicas, the proxy and the API's one-shot subcommands send their telemetry to the collector on other networks, and reach none of the four (SEC-14).
- The collector reads the host's filesystem as its image's user, with no Linux capability and a root filesystem that it can't write, so the host's own permissions bound what it reads.

## Consequences

- A replica that someone else controls reads and changes no stored log, trace, metric or silence.
- The four keep no credential of their own: what guards them is who joins their network, which the reference deployment's Compose files state.
- The collector reads no file that the host's permissions close to its user, such as the deployment's secrets.

## Status

Accepted.
