# ADR-0266: A service that a setting bundles keeps its tooling in every fork

## Context

The reference deployment bundles two services in whose place a provider can give its own: Postgres, with its backups and restores, and the self-hosted stack, Prometheus, Loki, Tempo, Alertmanager and Grafana. A setting of each deployment chooses, `DATABASE` and `TELEMETRY`, and a deploy runs only the services that the choice needs (ADR-0042, ADR-0044). No other service has such a choice. The backups go to a provider's bucket, and email goes through a provider's mail server, in every deployment that has them. The collector runs beside the API under each choice of `TELEMETRY` but `off`. Caddy and the server's tasks are the deployment itself, in whose place a fork on another platform writes its own (ADR-0020).
Files' bytes go to a provider's bucket in every deployment too (ADR-0106), and the malware scanner goes with `files` (ADR-0117). <!-- part: files -->

A fork whose every deployment uses a managed database holds the bundled one's tooling all the same, and its pipeline carries it where no setting reaches. Each run of the pipeline builds and scans the Postgres image beside the API's, a run on `main` publishes it, and a release tags and signs it (OPS-12). A deploy of a release verifies it, and `just server-check` pulls it, whatever the database. Two of the four jobs that run the end-to-end tests run those of the backups alone: in one run on `main`, the two took 51 of the 180 minutes of runners' time that the jobs of a product that has chosen its parts took together.

The alternative was an optional part for the bundled database, and one for the self-hosted stack, each of which a fork that never bundles its service would leave out as it leaves out any part that it doesn't keep (ARCH-07). It lost for these reasons:

- The choice between a bundled service and a provider's is a deployment's, which a setting makes anew at each deploy, and the deployments of one product may differ: a staging deployment runs the bundled Postgres on a server of its own, beside a production one whose database is managed (ADR-0075). A fork chooses its parts once, before its first release (ADR-0029, ADR-0209).
- A deployment that takes a service from a provider runs none of the bundled one's services, so a part would spare it no service.
  What made `files` a part was what a fork without uploads would still run and serve, a scanner and the routes that store files (ADR-0117). <!-- part: files -->
- The template proves what a removal leaves on a copy of the repository that runs `just checks`, whose tests run some functions of the deployment's scripts in a shell, such as the one that reads the settings. What only the image and the end-to-end tests would show of the copy is left to review (ARCH-07). A part for the database would reach steps that every deploy takes, such as the check that each of its two images is named by its digest, which would then run without the part's lines for the first time in a fork, unless CI ran the end-to-end tests on a copy too: in that run, the two jobs that run the tests other than the backups' took 67 minutes together.
- The database's tooling stands in more than files of its own. `deploy/postgres/`, `deploy/tasks/backups.sh`, `crates/xtask/src/restore.rs`, the end-to-end tests' `backups.rs` and `docs/operations/backups.md` held 2,893 lines, and the words `backup` and `pgbackrest`, in either case of their letters, stood on 506 lines of 57 other tracked files, the decision records aside, the deployment's other scripts among them. The server's tasks take the API's image and the Postgres image by position, where a marker deletes a line and puts none in its place (ARCH-07).

## Decision

- No optional part is made of the tooling of a service that a deployment's setting bundles: the bundled Postgres, with its backups and restores, and the self-hosted stack stay in every fork.
- Whether a deployment bundles such a service stays that deployment's setting, `DATABASE` or `TELEMETRY` (ADR-0042, ADR-0044).

## Consequences

- A product may bundle a service in one deployment and take it from a provider in another, and a deployment may change its choice at a later deploy.
- A fork whose every deployment uses a managed database still builds, scans and publishes the Postgres image in its pipeline, and signs it with each release, and its pipeline still runs the backups' end-to-end tests.
- No task of the template deletes such tooling. A fork that deletes it does so by hand, and tests what that leaves itself, as it does the manifests that it writes for another platform (ADR-0020).

## Status

Accepted.
