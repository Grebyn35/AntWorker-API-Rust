# ADR-0099: A restore serves before every file's bytes are back

## Context

With the bundled files bucket of ADR-0098, a restore onto a new server brings the bucket's objects back from its copy off the server, at the pace of the copy's provider. Measured from a server like the reference deployment's, 8 parallel downloads from Backblaze B2 reached about 80 megabytes a second: about 2 minutes for 10 gigabytes, 20 for 100, and 3.5 hours for a terabyte, against the 45 seconds that a small database's restore had taken.

The alternative was to keep the API down until every object was back, whose downtime grows with the files, with sign-in and every other route down for the files alone.

## Decision

A restore onto a new server serves once the database is restored, while the bundled bucket's objects come back from its copy. Until a file's object is back, its download answers 503 `files.restoring`, with `Retry-After`.

## Consequences

- The API is down only as long as the database's restore takes, whatever the files' size.
- A client's download of a file not yet back fails with a 503 that it retries, for as long as the copy takes to come back.
- Sign-in, and every route but the downloads of files whose bytes aren't back, serve while the copy comes back.

## Status

Superseded by ADR-0106.
