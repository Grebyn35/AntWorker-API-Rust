# ADR-0050: A deploy that ends before its replicas serve puts its files back

## Context

A deploy installs its release's deployment files, such as `compose.yaml`, `deploy.sh` and Caddy's configuration, into the deployment's directory before it starts its replicas. A deploy that refused or failed after that left the failed release's files there while the old replicas served, so the next task on the server found the files of a release that never served. A deploy can also end where nothing of its own runs after it, stopped by force, as by a reboot, and a copy of the files can fail partway, as on a full disk.

A deploy also does work once its replicas serve, such as the import into a managed Grafana. Putting the old files back after a failure there would leave the old release's files beside the new release's replicas, so a deploy is done once its replicas serve in place of the old ones.

## Decision

A deploy that refuses, or ends before its replicas serve in place of the old ones, puts back the deployment's files that it replaced. When it can't, because it was stopped by force or the copy failed, which it reports, the next deploy, backup or restore puts them back before anything else (OPS-14). Once its replicas serve, a deploy keeps its release's files, so between tasks, once a deploy's replicas have served, the deployment's directory holds the files of the last deploy whose replicas served (deploy.md, "The files on the server").

## Consequences

- Once a deploy's replicas have served, a deploy, backup or restore goes on with the files of the last deploy whose replicas served, whatever ended the deploys after it.
- A service that already read the new files keeps them until the next deploy makes it read its files.
- A failure after the switch, such as of the import, leaves the release that serves with its own files.
- The end-to-end tests kill a deploy before its replicas serve, make its put-back fail, and check what the next task puts back (OPS-14).

## Status

Accepted.
