# ADR-0204: A subcommand of the API writes the files' deleted bytes back from the bucket

## Context

The files bucket keeps what is deleted or replaced in it for some days, where the key pair on the server can't remove it (ADR-0202), and something has to write those bytes back after whoever holds the server deleted or replaced them. A restore of the database to an earlier moment looks for the bytes of each file that its rows named then, among them files whose rows have gone since the last daily run of the job that deletes unreferenced objects, which neither a row nor `object_deletions` names any more.

The alternatives were:

- a script on the server, which would read a listing's Extensible Markup Language (XML), page after page, in a shell, and which no test below the end-to-end tests could run;
- a run that reads the rows, and brings back only the objects that a row names or `object_deletions` records, which would leave out the objects whose rows went since the job's last daily run;
- S3's `CopyObject` of a version, which Backblaze B2's documentation doesn't say that it takes;
- a refusal of a moment that hasn't come, for which the API's clock gives no time of day, and which writes nothing anyway.

## Decision

The task that writes the files' bytes back is a subcommand of the API's binary, `restore-files`, which `just restore-files` runs on the server with a moment ([restoring bytes](../spec/files.md#restoring-bytes)). It reads the bucket alone, through the client of `platform` that the replicas use: it lists what the bucket keeps under the four prefixes of the module's keys, and writes again each object whose version at the moment isn't its current one, from that version, by reading it and writing its bytes, whatever the database holds, and deletes nothing (FILES-028, PLATFORM-096, PLATFORM-103). It adds `instant-xml`, which `rusty-s3` brings already, as a dependency of `platform`, to read the listing of versions.

## Consequences

- The run connects to no database, and its tests run below the end-to-end tests, against a bucket that keeps versions.
- What the job deleted between the moment and the run comes back too, until the job deletes it again, so a run brings back for that long the bytes of files that their users had deleted, or whose accounts were erased.
- Runs to different moments add up, and a run that stops is finished by the next, which leaves the objects already written.

## Status

Accepted.
