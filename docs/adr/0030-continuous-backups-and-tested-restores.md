# ADR-0030: Continuous backups and tested restores

## Context

The reference deployment can keep its database on the server that runs the API, so losing the server, or a mistake such as a wrong deletion, loses data unless a copy lives off the server. A backup that nobody has restored may not restore. Other deployments use a managed Postgres, whose provider backs it up, and every deployment holds secrets, such as the key ring of `ENCRYPTION_KEYS`, without which part of a restored database can't be read.

The alternative was a scheduled dump of the database, with `pg_dump`. It is simpler, but loses every change since the last dump, and restores only to the moment of one. Continuous archiving of Postgres's write-ahead log, beside base backups, reaches any moment that its retention covers.

## Decision

- The bundled Postgres archives its write-ahead log continuously and takes base backups on a schedule, through pgBackRest, encrypted before they leave the server, to an S3-compatible bucket off it, with retention. `just backup` takes a base backup on demand, and `just restore` restores the latest state, or the state at a moment (OPS-15).
- The end-to-end tests restore backups against the built image: to moments, after failures, and onto a new server (OPS-15).
- `docs/operations/backups.md` states the recovery targets, and what to keep where the server's loss doesn't reach it, such as the backups' passphrase and the encryption keys. A managed database's provider must give point-in-time recovery of its own (OPS-15).
- Each bucket of the deployment keeps what is deleted or replaced in it, where the key pair on the server can't remove it, for the days that `BUCKETS_KEEP_DELETED_DAYS` sets, as OPS-22 says.
- An alert fires when archiving the log fails, and another when the newest base backup is older than the schedule allows (OBS-14).

## Consequences

- Losing the server loses at most about a minute of changes, as the recovery targets say.
- A mistake can be undone to the moment before it, at the cost of every change after that moment.
- Every deployment that bundles its database needs a bucket at a provider off the server, and an operator who keeps its keys and passphrase where the server's loss doesn't reach them.
- A change that breaks a restore that the end-to-end tests make fails them, and CI runs them on every pull request and every push to `main`.

## Status

Accepted.
