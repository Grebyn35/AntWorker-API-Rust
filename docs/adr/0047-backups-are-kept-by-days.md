# ADR-0047: The bundled database's backups are kept by days

## Context

pgBackRest expires backups either by a count of full backups or by their age. Under a count, every full backup counts the same, whether the weekly schedule took it, or `just backup`, a restore or the first deploy did: a few full backups taken on demand expire the oldest ones early, and shorten how far back a restore reaches, with no setting changed.

## Decision

The bucket keeps the backups and the write-ahead log that reach back `BACKUP_RETENTION_DAYS` days: under pgBackRest's retention by time, a full backup expires only once a newer one is that old (backups.md, "What is backed up"; `deploy/postgres/pgbackrest.conf`). `deploy/settings.env.example` gives the setting's default.

## Consequences

- The full backups that `just backup` and the restores take never shorten the reach.
- What the bucket stores follows the full backups taken within the retention, however many they are.
- pgBackRest's retention reads no timelines, so a restore marks the full backup it starts from, which the retention then keeps until a backup taken after the restore is as old as the retention (OPS-15).

## Status

Accepted.
