# ADR-0103: A deploy recreates each service whose secret files changed

## Context

The deployment's services read their secrets from files that Compose mounts into their containers. `just server-setup` writes each secret as a new file in the place of the old one, and Compose mounts a file by its inode, so a running container keeps the secret it started with, and Compose recreates no service for a change of a secret file's content. A replaced key pair, such as the backups', took effect only once its service happened to restart.

The alternatives were:

- `just server-setup` writing each secret into the file in place, which a running container would see, but which a reader could find half written;
- each service reading its secrets anew, which a container whose file was replaced by a new one can't.

## Decision

A deploy recreates each long-running service whose secret files `just server-setup` or `just replace-key` replaced since it started, and a service that runs once, such as Postgres, only with the operator's consent, `--allow-restart` (OPS-14, deploy.md's Restarting a service that runs once). It tells which changed from a fingerprint of each service's secret files, the SHA-256 of each file's SHA-256 beside its path, which it records in the environment of each container that mounts them (deploy.md's Setting up a server).

## Consequences

- A secret changes with one deploy (OPS-14).
- The fingerprint reveals nothing of the files to anyone who couldn't read them already: only those who can read the files themselves can read the environments of the containers that mount them.
- A secret written again with the same content changes no fingerprint, and recreates nothing.
- A deploy that changes a secret that Postgres reads, such as the backups' key pair, refuses until the operator allows the restart, since restarting it interrupts requests.

## Status

Accepted.
