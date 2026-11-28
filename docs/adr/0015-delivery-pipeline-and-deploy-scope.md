# ADR-0015: Delivery pipeline and a single-host rolling deploy

## Context

What reaches a server has to be what was tested. An image that is rebuilt for a release can differ from the one its checks passed, a release cut by hand can come from a commit that never passed, and a migration that breaks the previous release breaks every deploy that runs both side by side. A percentage of lines covered is a gate that a test written only to raise it passes. A fork also needs a way to put the API on a server, and a template has to choose how much of that it carries.

The alternative for the deploy was to ship the Compose files with documented commands, and leave orchestration to the platform that each fork runs on. It is smaller, but every fork then writes its own rollout, its own rollback and its own checks of them, where one tooling, tested in CI against the real image, serves every fork that runs on one server.

## Decision

- Each pipeline run builds each image once per platform, then scans, boots, tests and publishes those same digests. `just release` asks for a release, and the first run on `main` that then passes releases it, tagging the commit `vX.Y.Z` or `vX.Y.Z-rc.N` (OPS-12).
- Every CI step that builds, checks, publishes or releases runs a `just` task, and `docs/operations/ci.md` lists the checks required for merging (OPS-10).
- Coverage is the map from behavior and rule IDs to tests, not a percentage of lines, as the testing rules state, and `check-test-map` reads it.
- Migrations are forward-only, in one directory, and follow expand and contract, so the previous release keeps working while a deploy runs both (DATA-09, DATA-10).
- The reference deployment's deploy rolls without downtime and rolls back on failure (OPS-14), with two colors of replicas on one server (ADR-0045). Its alert rules are the release's files, which no deploy generates or rewrites (OPS-14).
- Each container receives only the settings it reads (OPS-02).
- `just setup` and `just dev` work on Windows, macOS and Linux, with Docker available (OPS-20).

## Consequences

- What ships is exactly what was tested, and every release is a commit that passed every check.
- Removing or renaming a column takes two releases.
- A test exists because it proves an ID, and no threshold asks for one that proves nothing.
- The template carries and tests a deploy for one server, and a fork that runs elsewhere can use the published images with its platform's own rollout.

## Status

Accepted.
