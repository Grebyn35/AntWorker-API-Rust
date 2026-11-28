# ADR-0221: Replicas trust the proxy's network alone for the client IP

## Context

A replica takes the client IP from `X-Forwarded-For` only when the request comes from a trusted proxy (SEC-13), and that IP is what the IP limit counts the request under and what an audit entry records. In the reference deployment, every service has an address on its private networks: Grafana, the collectors and Postgres among them. A replica that trusted every peer on those networks would let any of those services that an attacker took name any client IP to the rate limits and the audit entries.

The alternative was to trust every peer on the deployment's private networks, which needs no network of its own, and no setting of its subnet.

## Decision

In the reference deployment, only Caddy and the replicas join the network `proxy`, whose subnet the setting `PROXY_SUBNET` fixes, and the replicas trust that subnet, beside the addresses that Caddy trusts in turn, so no other service of the deployment names a client to a replica (SEC-13, [deploy.md](../operations/deploy.md#tls-and-proxies)).

## Consequences

- A request that reaches a replica from any other of its networks counts as its sender's own, whatever its `X-Forwarded-For` says.
- `proxy` is the one network that Caddy shares with the replicas, so each request that Caddy forwards reaches a replica from that subnet.
- The subnet must overlap no other network of the server, and a change of it replaces the network: a deploy refuses it without `--allow-restart`, and with it stops Caddy and every replica, so the deployment serves no request for a while ([deploy.md](../operations/deploy.md)).

## Status

Accepted.
