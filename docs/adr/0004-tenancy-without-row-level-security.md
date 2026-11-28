# ADR-0004: Tenancy without row-level security

## Context

Postgres's row-level security can keep each query to its tenant's rows inside the database, whatever the application's query says. The question was what part, if any, it plays beside the scoped queries of ADR-0003. The options considered:

- (a) Row-level security as the main authorization layer, permissions included. It repeats in SQL the policy that ADR-0002 puts in `access`, so every permission is written and tested twice.
- (b) Row-level security as a backstop for tenant isolation only, with lookups by a key, such as a token's hash, before sign-in.
- (c) No row-level security. Tenant isolation comes from the scoped queries, a CI check and tests.

Even as a backstop, (b) shaped the modules' design: designing the first modules around it took proof types, lookups by key, changes of the session's context and copied names, to work around it. That made the template harder to read and to fork, for a guard that the application's own filters, checked by machine, already give.

## Decision

Option (c). There is no row-level security, and every query on user or workspace data carries its own filter (DATA-16). The application's filters are the guarantee, checked by machine and by test: `check-tenancy` fails a query of a workspace table that doesn't filter by tenant, as DATA-16's Check says what it reads, and a generated test sends each workspace route that addresses a row by ID the ID of a row in another workspace that the caller belongs to (DATA-16, TEST-08). Business rules stay in Rust: the schema holds no stored procedure and no `SECURITY DEFINER` function (DATA-07). The API runs as `app`, which changes data but never the schema (DATA-12).

## Consequences

- A query that forgets its workspace's filter is caught by the check or the tests, never by the database.
- A repository reads as plain SQL with a filter, and a new module's queries are written the same way, with no policy of the database to satisfy.
- The reads that cross tenants on purpose, such as an account's deletion and the sweeps of scheduled jobs, are each listed as DATA-16's exemptions, which review reads.
- A compromised API process reads and changes whatever `app` can, in every tenant. `docs/architecture.md` §7 lists the defenses for that case.

## Status

Accepted.
