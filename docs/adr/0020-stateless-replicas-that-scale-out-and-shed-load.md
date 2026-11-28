# ADR-0020: Stateless replicas that scale out and shed load

## Context

The API runs as replicas behind a proxy: on one server in the reference deployment, and on whatever a fork's operators run. An instance that queues every request it receives falls over under load instead of degrading. A deploy that stops a replica in the middle of its requests drops them. Replicas that keep state of their own need sticky sessions, and can't simply be added. Every replica's connections count against what Postgres allows, and every open stream of server-sent events (SSE) is held by one replica.

Two alternatives were set aside:

- A shared store beside Postgres, such as Redis, for the job queue's leases and the fan-out of events: every deployment would run one more service, and what commits with a unit of work, such as its jobs and its events, can't commit in a store outside its transaction (architecture §1).
- Manifests for container platforms, such as Kubernetes, Amazon Elastic Container Service (ECS) or Fly, shipped beside the single-server deployment: each would be a deployment that no test of the template runs, and none would match every platform that a fork's operators use.

## Decision

- Replicas keep no state that another replica needs, so any replica serves any request, with no sticky sessions, and scaling out means adding replicas (OPS-08). Postgres coordinates them, holding the rate limits, the idempotency records, the job queue with its leases, and the event log (architecture §1).
- An instance opens at most its pool and the listener, and logs that number, and a deploy refuses replicas whose connections wouldn't fit within Postgres's (OPS-18). The listener needs a direct connection to Postgres, which rules out PgBouncer in transaction mode (architecture §9).
- Each replica's hub loads each committed event once, and delivers it to the streams allowed to receive it (PLATFORM-027, SEC-19).
- Every request that a route serves, but the health probes, has a timeout, and a concurrency limit sheds the excess with 503 and `Retry-After` (OPS-07). Each replica runs within the deployment's limits on CPU and memory (architecture §9).
- An instance is ready while the database answers it and it isn't draining, and the proxy sends requests only to ready replicas. On shutdown, readiness turns off first, and the instance drains within the container's grace period (OPS-05, OPS-06).
- No setting gives the runtime's worker threads: it has those that tokio gives it, and a subcommand refuses to start while `TOKIO_WORKER_THREADS` is set (PLATFORM-109).
- `just load-test` measures what one replica serves, before each final release (OPS-16).
- The template's deployment is the single-server one of architecture §9. No manifest for another platform ships with it: the image and its settings don't depend on a platform, and [deploy.md](../operations/deploy.md#on-another-platform) states what any platform must provide.

## Consequences

- Capacity grows with replicas until Postgres, which every replica shares, bounds it by its connections or by its own load.
- An overloaded replica answers 503 at once, with the time to try again in `Retry-After`, rather than holding requests in a queue without bound.
- A stream lives on one replica, so a deploy closes it, and its client reconnects to another replica (OPS-06).
- A fork that runs on another platform writes its own manifests from the stated requirements, and tests them itself.

## Status

Accepted.
