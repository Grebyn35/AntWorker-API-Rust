# ADR-0060: A restore reaches every moment the retention covers

## Context

A replay to a moment stops before the first commit or rollback after it, and Postgres ends a replay whose target no commit or rollback follows with an error, without reaching it. Such moments exist: one while an earlier restore ran, after the moment it named and before its timeline, Postgres's name for a history of the database that branches off at a restore, began, since nothing commits on the database it replaces meanwhile, and one after the last change that a lost server archived. ADR-0058 left them to the moment that a restore named, or to the latest state, rather than recording each restore's run in the bucket, and a restore to one failed with the API down.

It missed a third way. Postgres's error comes once it has replayed everything that the bucket holds on the timeline, and nothing that the bucket holds changed after the moment on that timeline, so the database stood at the moment as it stood at the timeline's end in the bucket, which a replay along the timeline to its end reaches.

## Decision

- A restore recovers the database as it stood at any moment the retention covers, a moment that an earlier restore went back past, and one while an earlier restore ran, included (OPS-15).
- A moment that no commit or rollback the bucket holds follows on its timeline is recovered as of that timeline's end in the bucket: once Postgres ends the replay to the moment without reaching it, the restore restores the backup again and replays the timeline to its end, waiting for each replay as long as it advances. It names the time of the last commit it replayed, or, when it replayed none, the backup it started from (OPS-15; backups.md, "Restoring").
- A restore that finds Postgres running the database the bucket backs up, with its log reaching the bucket, first commits a transaction of its own, which pgBackRest's check archives, and names the moment that returns the database to how it found it (OPS-15).

## Consequences

- An operator need not find the moment that an earlier restore named: a restore to a moment that no commit follows reaches it.
- A restore to such a moment restores the backup and replays the log twice, while the API is down.
- A segment of the log that the bucket lacks ends both replays there, as it ends a restore of the latest state.
- A restore that went back too far, or shouldn't have run, is undone by a restore to the moment it named.

## Status

Accepted.
