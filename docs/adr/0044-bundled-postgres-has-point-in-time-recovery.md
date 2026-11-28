# ADR-0044: The bundled Postgres has point-in-time recovery through pgBackRest

## Context

The reference deployment bundles Postgres on its server, which needs backups with retention, and restores that CI tests (ADR-0030). The choice was between scheduled dumps and point-in-time recovery. A scheduled `pg_dump` needs no image of the deployment's own, but loses up to its interval of changes with the server, and restores only the moments at which it ran. Point-in-time recovery loses about a minute of changes, and returns the database to any moment its retention covers, at the cost of a Postgres image that the pipeline builds, scans and signs.

Of the tools for it, pgBackRest archives the write-ahead log from inside Postgres's container, so the image is the official one with pgBackRest added, at a version that can be pinned. The other tools weighed either hadn't confirmed their support of the Postgres version or shipped no image.

## Decision

The bundled Postgres archives its write-ahead log continuously, and takes base backups on a schedule, to an S3-compatible bucket off its server, encrypted before they leave it, with retention (OPS-15). pgBackRest does both, in an image that the pipeline builds beside the API's: the official Postgres image, pinned by digest, with pgBackRest at an exact version (OPS-12; release.md). A managed Postgres provides point-in-time recovery of its own (OPS-15).

## Consequences

- Losing the server loses at most about a minute of data, and a restore can return the database to the moment before a mistake.
- The pipeline builds a second image, the deployment's Postgres, beside the API's, and scans, tests and publishes it as it does the API's (OPS-12).
- Archiving that fails would end the recovery point silently, so an alert fires on it (OBS-14).
- The bucket is a provider's, off the server: one on the server would lose what it holds with the server.

## Status

Accepted.
