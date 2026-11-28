# ADR-0213: A test proves the upgrade of a database

## Context

A new deployment applies every migration at once, and an existing one applies a release's new migrations on top of those it already holds. Both have to end with one schema. A fork makes the two orders differ further: a migration that it ports from the template may carry a timestamp before that of the last migration that the fork's newest release holds, so it runs among the migrations on a new database and after them on an upgraded one.

Two alternatives were considered:
- A task of its own that applies a release's migrations. Only the API's own migrator applies them as the release did, and a test can hand that migrator another set of files.
- A check that refuses a new migration whose timestamp comes before the release's last. A fork would then rename each migration that it ports.

## Decision

A test proves the upgrade (DATA-11): it applies every migration to one empty database, and to a second the migrations that the newest release holds, then the migrations as they are, and compares the two schemas by the lines that it reads of each one's catalog. In a repository without a release, the second database takes every migration as the first does.

A new migration may come before one of the release's, and the test fails when the two schemas then differ.

## Consequences

- An upgrade that would leave a database with another schema than a new one fails `just test` before any release ships it.
- A fork ports the template's migrations under their own names.
- The test sees only what it reads of the catalogs, so a difference in anything else passes it.
- `just test` takes the newest release's migrations from that release's tag before the tests run.

## Status

Accepted.
