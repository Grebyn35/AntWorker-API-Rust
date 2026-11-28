# ADR-0200: A weekly list of the third-party images' vulnerabilities, which fails on none

## Context

The image scans read the images that this repository builds, the API's and its Postgres's. The reference deployment runs third-party images beside them, such as Grafana's, Caddy's and Prometheus's, pinned by digest in its Compose files, which no scan read. The deployment runs each as its maker built it, so only its maker fixes a vulnerability in it, and the fix comes with the release that its pin moves to, which a pull request proposes every week. A scan of the services' images at their newest releases found vulnerabilities that have a fix and are rated critical or high in four of them.

The alternatives were:

- no scan of them, which leaves no one to read what a deployment runs beside the API;
- a weekly job that fails while an image holds such a vulnerability, which would fail most weeks with nothing to do but wait;
- a scan that fails every push and every release, as the scans of the images this repository builds do, which would stop both until each maker ships.

## Decision

A weekly job lists, for each third-party image that the reference deployment's Compose files pin, the vulnerabilities that have a fix and are rated critical or high, and fails on none of them (SEC-15, `third-party-scan` in `docs/operations/ci.md`). A product reads the list by the time frames it sets itself (ADR-0183).

## Consequences

- What a deployment runs beside the API is read every week, and the list shows when moving a pin fixes something.
- Nothing stops a push or a release for a vulnerability that only an image's maker can fix.
- A vulnerability in a third-party image is a product's to weigh, by its own time frames, rather than a failure of the template's checks.

## Status

Accepted.
