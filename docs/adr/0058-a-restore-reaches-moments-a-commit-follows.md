# ADR-0058: A restore reaches each moment that a commit in the bucket follows

## Context

A restore is to return the bundled database to any moment its retention covers, so that a restore that went back too far is undone by another (OPS-15). A replay to a moment stops before the first commit after the moment, and Postgres ends a replay whose target no commit follows with an error, without reaching it. A restore stopped the replicas, then Postgres, so the log of the database it replaced ended at that database's last change: a restore to a moment after that change failed once the data directory had moved aside, with Postgres and the API down, and no moment returned the database to how a restore had found it.

A transaction of the restore's own, committed before it stops Postgres, puts a commit after every moment until the restore began. Two kinds of moment stay out of reach even so: one while an earlier restore ran, after the moment it names, since nothing commits on the database it replaces until its own timeline, Postgres's name for a history of the database that branches off at a restore, begins, and one after a lost server's last archived change. The alternative was to record each restore's run in the bucket, for the plan to reach or refuse such a moment. It would add code, and still fail when the record is missing.

## Decision

- A restore reaches the bundled database as it stood at any moment the retention covers that a commit in the bucket follows on its timeline.
- A restore that finds Postgres running the database the bucket backs up, with its log reaching the bucket, first commits a transaction of its own, which changes nothing, so that it reaches every moment until it began, and names the moment that returns the database to how it found it.
- A moment that no commit follows, such as one while an earlier restore ran or after a lost server's last archived change, is left to the moment that a restore named, or, after the server's loss, to the latest state.
- A restore refuses a moment that the server's clock hasn't reached, before anything stops, since no commit can follow it.

## Consequences

- A restore that went back too far, or shouldn't have run, is undone by a restore to the moment it named.
- A restore to a moment that no commit follows still fails once its replay ends short, with the data moved aside and the API down, and the operator restores to the moment that a restore named, or to the latest state, instead.
- Each restore that finds the database running waits, while the API is stopped, for pgBackRest's check to archive its transaction.

## Status

Superseded by ADR-0060.
