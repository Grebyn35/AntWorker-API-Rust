# ADR-0203: A restore from the bucket as it stood at a time begins its backups anew

## Context

A restore that reads the backups as their bucket held them at a time (ADR-0202) restores a database whose history the bucket's current backups may not share. Postgres numbers the timeline that the restore begins one past the newest that the bucket held at that time, and an earlier restore may already have begun a timeline of that number in what the bucket holds now, to whose log pgBackRest refuses to add another's, so the archiving stops. The restore may also run on a new server, whose URLs hold other passwords than the restored database's roles.

The alternatives were:

- leaving what the bucket holds as it is, which stops the archiving wherever the timelines' numbers meet;
- deleting it only where the numbers meet, which gives the restore two paths, and leaves the records of two histories in one bucket to agree;
- deleting it once the replay has ended, when Postgres may have archived its timeline's history file into the stanza that goes, pgBackRest's record of the database with its backups and its log in the bucket.

## Decision

Such a restore begins the bucket's backups anew (OPS-22, [backups.md](../operations/backups.md#restoring-from-backups-that-were-deleted)):

- once pgBackRest has restored the data, and before Postgres starts on it, pgBackRest deletes its stanza in the bucket by name, which the bucket keeps as it kept what it held, and creates it again once Postgres has replayed the log;
- the restore checks nothing of the database it replaces, marks no backup, records no timeline's beginning, and names no moment that undoes it;
- it runs `bootstrap` before `migrate`, which sets the passwords of the restored database's roles from the server's URLs.

## Consequences

- The restored database's archiving and backups go on in the bucket, whatever timelines it held.
- The restores that follow reach back to that restore's full backup, and a moment before it only through another restore from what the bucket held before, for as long as the bucket keeps it.
- A restore onto a new server, whose first deploy served a database of its own, ends with the roles' passwords that the new server's URLs hold.

## Status

Accepted.
