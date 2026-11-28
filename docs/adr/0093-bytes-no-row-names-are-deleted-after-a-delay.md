# ADR-0093: Bytes that no row names are deleted after a delay

## Context

`files` keeps each file's bytes as an object in a bucket, and what the API knows of the file as a row in Postgres. A row goes in ways that the module's own statements don't see: the deletion of a workspace or a user cascades to it (DATA-05), and an upload writes its object before the unit of work that records its row, which may never commit (ADR-0096). The schema holds no trigger that could record either (DATA-07). And a restore of the database to an earlier moment brings back rows that were deleted since, whose bytes must still be in the bucket.

The alternatives each missed one of these:

- a trigger that queues an object when its row goes, which DATA-07 forbids, and which a cascade would need;
- deleting the object with its row, or a queue that the module's own deletions fill, which miss the rows that a cascade deletes and the uploads whose row never commits;
- deleting the object at once, after which a restore of the database would bring back rows without bytes.

## Decision

No statement deletes bytes when it deletes a row. Two periodic jobs compare the bucket with the rows that name objects, and delete an object only once `FILE_DELETION_DELAY_DAYS` have passed since the first of the two found it unnamed (FILES-011, the files spec's Deleting bytes):

- `files.find_unreferenced_objects`, every day, records each object that no row names and that the bucket wrote an hour or more before, past the time an upload takes to commit its row, with the time at which its bytes may go.
- `files.delete_unreferenced_objects`, every hour, deletes each recorded object whose time has passed and that still no row names.

The delay is set to outlast what a restore of the database reaches: unless the setting says otherwise, the reference deployment sets it from the bundled database's backup retention, and with a managed database an operator sets it to the provider's recovery window where that is longer than the default.

## Consequences

- A restore of the database to any moment that its backups reach finds the bytes of every file it brings back, however each row went.
- The bucket keeps, and its provider bills, each deleted file's bytes for the delay.
- The comparison lists the module's objects in the bucket each day, so its work grows with the bucket.
- The jobs span every workspace and user, so they select objects by key alone, as DATA-16 allows.
- After a restore, the objects of the uploads made after the moment it restored have no row, and go after the delay.

## Status

Accepted.
