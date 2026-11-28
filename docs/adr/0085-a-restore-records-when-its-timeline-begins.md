# ADR-0085: A restore records in the bucket when its timeline begins

## Context

Each restore begins a timeline, Postgres's name for a history of the database that branches off at a restore, and a moment belongs to the timeline that was live then (OPS-15). A restore to a moment has to know which timeline that was, and so when each timeline began, to the precision of the moments that it restores to. Postgres stamps each commit with the server's clock, to the microsecond.

The alternatives were:

- The second at which the timeline's history file reached the bucket, by the bucket provider's clock. It comes after the timeline began, by however long the archive takes, so a moment in the second that a timeline began, and one while the API served behind a slow archive or a provider's clock that runs behind, lands on the wrong timeline.
- A record on the full backup that the restore starts from, which a later full backup of the timeline that the restore abandons can outlive.
- The last commit of each timeline, read from the archived log, which the plan would have to fetch, decrypt and decode.
- Restoring a moment while an earlier restore ran as that restore's result, which needs a record of the moment that restore named all the same, and so removes no mechanism.

## Decision

- Before it stops Postgres, once nothing commits on the database it replaces, a restore records in the bucket when its timeline begins, by the server's clock, to the microsecond, as an annotation of the newest full backup (OPS-15, [backups.md](../operations/backups.md#restoring)). A restore from the backups as their bucket held them at a time records none (ADR-0203).
- A restore's plan reads from those records which timeline was live at a moment. A timeline whose record no backup holds any longer began, for the plan, before every backup the bucket holds. A moment while an earlier restore ran, before the beginning it recorded, belongs to the timeline that restore replaced, and is restored as ADR-0060 says.
- A restore whose record fails, as when the bucket stops answering, refuses, whatever its options, and starts again what it stopped when Postgres runs the database it found: without the record, a later restore would put the moments before this one on its timeline.

## Consequences

- A moment is planned on the timeline that was live then by the server's clock, which neither the archive's delay nor the provider's clock moves.
- The newest full backup is the last that pgBackRest expires, so a record outlives every backup that reaches a moment before its timeline began.
- A bucket that holds a timeline whose beginning no backup records, beside a backup from before that timeline, can't tell which timeline a moment before the later records belongs to: a restore refuses such a moment before anything stops, and still restores the latest state.

## Status

Accepted.
