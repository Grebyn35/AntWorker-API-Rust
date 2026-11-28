# ADR-0202: The buckets keep what a key pair on the server deletes

## Context

The reference deployment's server holds the key pair of each bucket it writes to, such as the backups' bucket. Under ADR-0102's rule, a bucket kept no deleted or replaced version for more than a day, so whoever held the server, or one bucket's key pair, could delete the data and each copy of it.
The files bucket's key pair is on the server too, beside the backups' bucket's. <!-- part: files -->

The alternatives were:

- no protection, as under ADR-0102;
- a lock on each object for a period, which refuses the replacement of the files that pgBackRest rewrites at each backup, and its expiry's deletions;
- a second copy at another provider, which doubles what the buckets cost, and adds a key pair and a restore to test.

The backups' bucket alone was an alternative too, which leaves the files' bytes to whoever holds the server. <!-- part: files -->

## Decision

Each bucket of the reference deployment keeps what is deleted or replaced in it for the days that `BUCKETS_KEEP_DELETED_DAYS` gives, 7 unless it says otherwise, where the key pair on the server can't remove it: its versioning is on, a lifecycle rule expires each noncurrent version, the one that a deletion or a new write of its object leaves behind, that many days after it became one, and the key pair may neither delete a version nor write the versioning or the lifecycle (OPS-22).

- `just server-check` tries it rather than read the key pair's permissions, which each provider names its own way: it writes an object, deletes it by name, asks for the deletion of the version that the bucket kept, and reads that version again ([Checking a server](../operations/deploy.md#checking-a-server)).
- A restore reads the backups as their bucket held them at a time (ADR-0203).
- At 0, for a provider that can't keep a version from a key pair, ADR-0102's rule holds.

A task writes the files' bytes back as the bucket held them at a moment (ADR-0204). <!-- part: files -->

This supersedes ADR-0102.

## Consequences

- What a key pair on the server deletes or replaces stays in its bucket for those days, so a restore reaches back to what the bucket held before.
- The buckets store what was deleted in those days too, about a fifth more of the backups at 7 days beside the default retention.
- What a user erased stays in a bucket that many days longer.
- With the setting above 0, `just server-check` writes to each bucket, since it tries the deletion itself.
- A provider that can't keep a version from a key pair gets the weaker rule of ADR-0102.

## Status

Accepted.
