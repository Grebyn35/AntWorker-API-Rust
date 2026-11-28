# ADR-0210: Indexes of earlier tables are built concurrently, outside a transaction

## Context

A migration that runs in a transaction, as every other kind does, leaves no trace when it fails (PLATFORM-005). A transaction keeps every lock it takes until it ends, and building an index takes a lock that keeps the table's writes waiting for as long as the build lasts. During a deploy the previous release's replicas still serve, so an index built in its migration's transaction holds up every write of a table that holds data, in the middle of the deploy. Postgres builds an index `CONCURRENTLY` without holding up writes, but only outside a transaction, and a build that fails then leaves an index that can't be used.

Two alternatives were considered:
- Every index built inside its migration's transaction. It keeps every migration's failure without a trace, and the table's writes wait for the build.
- A migration that may run any statements outside a transaction. A failure part way would leave behind whatever ran before it, which nothing bounds.

## Decision

One kind of migration runs outside a transaction: one marked `-- no-transaction` that holds the build of one index, `CREATE INDEX CONCURRENTLY IF NOT EXISTS`, `UNIQUE` or not, and nothing else. `migrate` refuses every other migration so marked (PLATFORM-005).

A build that fails leaves an index that can't be used and no record of the migration, and the next run of `migrate` drops that index before it builds it again (PLATFORM-005).

An index of a table that another migration created is built so, in a migration of its own (DATA-10), which `check-migrations` holds.

## Consequences

- An index added to a table that holds data keeps none of its writes waiting while two releases serve.
- A failed build is the one failed migration that leaves something behind: an index that no query uses, until the next run of `migrate` drops it.
- An index of an earlier table takes a migration of its own, so a change that adds several adds as many migrations.
- No other form of migration runs outside a transaction, not even one that holds `DROP INDEX CONCURRENTLY`, which `migrate` itself runs so for an index that isn't valid: another form needs a change of `migrate`.

## Status

Accepted.
