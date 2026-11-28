# ADR-0102: The deployment's buckets keep no noncurrent version past a day

## Context

A bucket whose versioning is on keeps what is deleted in it as a noncurrent version: a deletion by key alone, as S3's protocol makes one without a version's ID, leaves the bytes in the bucket. Some providers version every bucket, as Backblaze B2 does. The backups' bucket would then go on storing every backup that pgBackRest's retention lets go, which restores nothing.
The bucket of files' bytes would keep the bytes of every file that the API deleted once its delay had passed (ADR-0093). <!-- part: files -->

The alternative was for the API to delete every version of each object that it deletes, which Cloudflare R2, which keeps no versions, can't list, and which would still leave the backups' bucket, whose objects pgBackRest deletes, to the same rule. <!-- part: files -->

## Decision

Every bucket of the deployment has its versioning off, or an enabled lifecycle rule of the whole bucket that expires each noncurrent version a day after it becomes one, such as Backblaze B2's "Keep only the last version of the file". `just server-check` reads each bucket's versioning and lifecycle rules, and fails otherwise.
The rule holds the files' bucket as it holds the backups'. <!-- part: files -->

## Consequences

- What is deleted in a bucket leaves it within days, whatever its provider's default.
- `just server-check` reads each bucket with the key pair that the server holds for it, so it also fails on a key pair that can't read its bucket.
- Nothing keeps the backups from whoever holds the server's key pairs, which ADR-0202 then changed.

## Status

Superseded by ADR-0202.
