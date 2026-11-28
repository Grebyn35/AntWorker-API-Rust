# ADR-0057: Nothing a deploy leaves on the server grows without bound

## Context

A deployment's server keeps what each deploy leaves behind. Docker's default log driver never rotates its file, and Caddy's log grew by a line for each failed health check of the idle color's replicas, which fail by design (ADR-0045). Every release, and every pin that a release moved, left its images, and every deploy left a folder of its release's files. Left alone, they fill the disk.

The alternative was to leave their removal to the operator, with an alert on a disk that fills: an alert that comes late, for work that every deploy can do.

## Decision

Every container's log is capped and rotated. Once a deploy's replicas serve, it removes the files of every other release that the server holds, and the images of the deployment's repositories that no container uses and that neither its chosen services nor its tools name, so the previous release's API image stays for a rollback (OPS-14). The data that a restore moves aside stays until the operator removes it, and `just status` shows it (OPS-19).

## Consequences

- What deploys leave on the server doesn't grow with the number of deploys.
- A rollback to the release that served before the deploy pulls nothing, and one to an older release pulls its image again.
- An image of another repository stays, whoever pulled it.
- The data that a restore moved aside is the operator's to remove, since a restore that fails may need it put back (backups.md, "Restoring").

## Status

Accepted.
