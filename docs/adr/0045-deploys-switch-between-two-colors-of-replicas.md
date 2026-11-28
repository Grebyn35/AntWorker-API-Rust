# ADR-0045: Deploys switch between two colors of replicas behind Caddy

## Context

A deploy of the reference deployment has no downtime, on one server (ADR-0015). The API runs there as several replicas behind Caddy, which sends requests only to the replicas that its health checks find ready. The tools weighed for the deploy each lacked a piece:

- Kamal gave a role one target per host, so it couldn't run several replicas on one host.
- docker-rollout renamed the containers on each deploy, so Caddy could reach them only as upstreams found at run time, which it didn't health-check.
- Docker Swarm's rolling updates answered requests through its virtual address with 502 meanwhile, and `docker stack deploy` exited with success after a rollback.
- Docker Compose has no rolling update of its own.

## Decision

The deploy is a script of the deployment's own around Docker Compose, the release's `deploy.sh`, which runs on the server with the release's images once `just deploy` has copied the release's files there (architecture, §9). The API runs in two colors, blue and green, of N replicas each. Caddy names every replica of both colors and checks each one's readiness, so a replica that isn't running fails its check and gets no request. A deploy starts the idle color, waits until Caddy finds every new replica ready, then stops the live one, whose replicas drain; when a new replica doesn't become ready, the deploy removes the new replicas, and the old ones go on serving, unless it stopped them to replace their network (OPS-14).

## Consequences

- Both colors run while a deploy runs, so the budget of database connections counts both (OPS-18), and migrations follow expand and contract, so both colors work during the switch (DATA-10).
- The idle color's replicas fail Caddy's checks between deploys, by design.
- The deploy is code of the template's own, which the end-to-end tests run against the real images under continuous requests (OPS-14).
- A server needs no agent and no checkout: the release's files and its signed images are all a deploy takes.

## Status

Accepted.
