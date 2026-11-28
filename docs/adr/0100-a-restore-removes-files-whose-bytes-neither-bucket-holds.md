# ADR-0100: A restore removes each file whose bytes neither bucket holds

## Context

The bundled files bucket of ADR-0098 copies each object off the server within about a minute of storing it. A server lost within that minute can leave a file whose row reached the database's backups and whose object never reached the copy, so a restore onto a new server brings back a row without bytes: at most about a minute's uploads, each time a server is lost.

The alternatives were:

- listing such a file as lost, with a download that answers 410, which tells its uploader what to send again, at the cost of a state that every client shows and every fork carries;
- making each upload wait until its object is off the server, which slows every upload, and fails uploads while the copy's provider doesn't answer.

## Decision

A restore removes each file whose object neither the bundled bucket nor its copy holds, records the entry `file.lost` in its workspace's log, and prints how many files each workspace lost. Every file that the API lists can then be downloaded, and such a file is gone as an upload whose row the lost server hadn't archived is.

## Consequences

- No client shows a lost file, and no fork carries such a state.
- An uploader learns of the loss from the workspace's log, or by not finding the file, and sends it again.
- A restore that read another deployment's copy, or an empty one, would remove nearly every file, so it has to refuse such a copy.

## Status

Superseded by ADR-0106.
