# ADR-0083: A restore marks its backup before the replicas stop

## Context

A restore marks the full backup it starts from in the bucket, so that the retention keeps it until a backup taken after the restore is as old as the retention: without the mark, the retention could expire the backup that the restored timeline's first moments replay from (OPS-15). The mark can fail, as when the bucket stops answering, or when an `expire` removed the backup after the restore planned it. A mark made once Postgres, the replicas and the backups have stopped leaves the API down, with the data in place, when it fails.

The alternative was to keep the mark after the replicas stop, and to start them again when it fails, as a failed transaction rolls back. That interrupts the API on every such refusal, and starting the replicas again depends on Postgres's state, which differs from one restore to another: running, stopped, replaying the log, or a new server's empty database.

## Decision

After pgBackRest's first check, a restore stops the backups, so that no `expire` runs, and marks the full backup it starts from, and only then stops the replicas. A restore whose mark fails refuses before the replicas stop, whatever its options, and starts again the backups that it stopped only when Postgres runs the database it found (OPS-15, [backups.md](../operations/backups.md#restoring)). A restore from the backups as their bucket held them at a time marks none (ADR-0203).

## Consequences

- An API that served before a restore whose mark fails serves throughout it, and its data is unchanged.
- `--allow-unarchived`, which lets a restore go on without what the bucket lacks, doesn't let it go on without the mark, which the reach of the backups needs.
- A restore that refuses or fails after its mark leaves the mark, which keeps the backup as a restore's does, until a backup taken after it is as old as the retention.
- Where Postgres doesn't run the database the restore found, a failed mark starts nothing, since the backups depend on Postgres, and the operator restores again once the bucket answers.

## Status

Accepted.
