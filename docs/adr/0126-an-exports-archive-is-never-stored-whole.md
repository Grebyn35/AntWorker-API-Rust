# ADR-0126: An export's archive is never stored whole

## Context

A user's export is one ZIP file of every module's documents of them, which a job builds and the user then downloads (ADR-0031). A download may be cut short, by a slow link or by a deploy that drains a replica, and its client then resumes it with a `Range` (OPS-06), so every download of one export has to give the same bytes. The archive could be stored whole, or built anew at each download.

- Stored whole in object storage, it would need a bucket, which a product without uploads doesn't keep, for exports alone.
- With uploads, an archive stored whole would also copy the bytes of the user's files, through the server twice, into a second object as large, or, stored in Postgres, write them into the database, its write-ahead log and its backups. <!-- part: files -->
- Built anew at each download, its bytes would change with the user's data, so a download cut short couldn't resume.

## Decision

The archive is never stored whole:

- The export's job stores each module's documents in Postgres, deflated, in chunks of at most 1 MiB, with each document's entry (PLATFORM-084, ACCOUNTS-023).
- For each file whose bytes the archive holds, the job stores a row of `exported_files`, which names the file's object, with its size and the CRC-32 (cyclic redundancy check) that its upload recorded, and the object stays in the bucket while the export lasts (FILES-025, FILES-026). <!-- part: files -->
- The download lays the ZIP file out from what the job stored, the same bytes at every download, and serves any range of it (PLATFORM-083, PLATFORM-081, ACCOUNTS-026).

## Consequences

- A download cut short resumes with a `Range`, since an archive's entries, their checksums and the time in their headers are stored.
- The archive copies none of the files' bytes, and a file's object outlives the file's deletion while an export names it (FILES-011). <!-- part: files -->
- The layout of the ZIP file is the platform's own code, since no crate lays out an archive whose entries' bytes it doesn't hold, or serves a range of one.
- A download reads its documents from Postgres as it streams them, after its own unit of work has committed, so a read that fails then ends the body short of its `Content-Length`, which its client takes for a cut download.

## Status

Accepted.
