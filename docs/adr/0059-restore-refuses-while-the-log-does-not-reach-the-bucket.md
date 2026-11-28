# ADR-0059: A restore refuses while the database's log doesn't reach the bucket

## Context

Archiving of the write-ahead log can fail for days unnoticed, such as on a deployment whose alerts reach no one yet. A restore that found Postgres running the database the bucket backs up, with pgBackRest's check failing on it, printed the error and went on. That left the changes that the bucket lacks only in the data the restore moves aside, while the API served the restored, older database, and named no moment that undoes it, as a restore otherwise does (ADR-0060).

The alternative was to go on and say so, as that restore did. A warning in the middle of a restore's output is too weak for what it costs.

## Decision

- A restore that finds Postgres running the database the bucket backs up, with its log not reaching the bucket, as pgBackRest's check finds, refuses before anything stops, and one whose transaction, or the check that archives it, fails once the replicas have stopped starts them again and refuses, unless `--allow-unarchived` lets it go on (OPS-15).
- Postgres still replaying the log, as after a restore that failed during its replay, isn't running the database the bucket backs up: a database in recovery takes no writes, and holds only what the bucket gave it, so a restore that finds it checks nothing. Nor does a restore from the backups as their bucket held them at a time, since what the bucket holds isn't what it restores from (OPS-15).
- On a new server, Postgres runs an empty database, which the bucket doesn't back up, so a restore there goes on.

## Consequences

- Unless `--allow-unarchived` lets it, a restore that checks the bucket serves no older database while changes that the bucket lacks would stay only in the data it moved aside.
- An operator whose archiving fails fixes it first, as the runbook of its alert says, or restores anyway with `--allow-unarchived`, which names no moment that undoes the restore (backups.md, "Restoring").
- The first check runs while the API still serves, and waits as long as one segment of the log takes to reach the bucket.

## Status

Accepted.
