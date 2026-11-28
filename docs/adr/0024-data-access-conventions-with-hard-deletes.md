# ADR-0024: Data access conventions, with hard deletes

## Context

Every module stores rows, and the same questions come up in each: where IDs and timestamps come from, how a query stays in step with the schema, how a concurrent edit is caught, what a constraint violation becomes, how a migration runs beside the previous release, and what deleting a row means. Answered module by module, they would get as many answers. Random IDs fragment indexes. Timestamps taken from each replica's clock disagree with each other and with the database's. SQL checked only when it runs fails in production. A constraint violation that nothing maps becomes a 500 that the client can't act on.

For deletion, the alternative was a soft delete: a flag or a `deleted_at` column that hides a row instead of deleting it. It makes a deletion easy to undo, but the data stays after its user asked for it to go, every query must filter the flag, and what a deletion takes with it is decided in the code rather than in the schema.

## Decision

- IDs are UUIDv7, from the database's `uuidv7()`: the column default, or, for a row whose secret is encrypted bound to its ID, a statement just before the insert. The application's code creates no row's ID (DATA-02, DATA-08).
- Stored timestamps, and expiry checks, come from the database's clock (DATA-03).
- SQL is checked at compile time, through sqlx's macros and a committed offline cache of the queries, but in the few places that DATA-14 allows, and a repository's function takes its operation's unit of work, never a pool or a connection (DATA-15).
- A resource that a client edits carries an `ETag` of its version, and an update with a stale `If-Match` fails with 412, while one without `If-Match` applies as sent (API-13, DATA-18).
- Each constraint that a repository relies on maps to a named domain outcome, and a violation that it doesn't map is internal (ERR-05).
- Migrations are forward-only, in one directory, each named by the module that owns what it creates, and follow expand and contract (DATA-09, DATA-10). The schema's names follow DATA-01.
- Deletes are hard deletes: rows are deleted, and no table or view has a soft-delete column (DATA-06). A reference is a foreign key that declares what deleting its target does, but for the three kinds that DATA-05 names, so the schema says what goes with a row (DATA-05).

## Consequences

- Ordering and expiry agree across replicas, since one clock gives every stored time.
- A query that doesn't match the schema doesn't compile, and a change of a query or a migration rewrites the cache with `just prepare` (DATA-14).
- A client that sends `If-Match` can't overwrite a newer change; one that doesn't keeps last-write-wins.
- A column or a table is removed or renamed only after a release in which no code uses it (DATA-10).
- A deleted row is gone, with the rows that cascade from it. A mistaken deletion is undone by restoring the database to a moment before it, which undoes what came after it too (OPS-15).

## Status

Accepted.
