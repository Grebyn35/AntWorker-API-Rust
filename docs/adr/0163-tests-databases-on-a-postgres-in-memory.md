# ADR-0163: The tests' databases are on a Postgres of their own, in memory

## Context

Each integration test that uses the database runs on a fresh database of its own (TEST-05), which the run drops as the test ends (OPS-21). Each drop of a database asks the Postgres server for a checkpoint, so a run of the tests on the development Postgres wrote about what each test's database holds, 10 megabytes for each test: measured, 10.3 gigabytes in a run of 233 seconds. A machine that runs the tests many times a day writes over a hundred gigabytes a day so, and a hosted server whose provider limits its writes stops being usable (ADR-0084).

Four alternatives lost:

- The development Postgres, which wrote those gigabytes.
- The development Postgres with its data in memory, which loses the development database whenever its container stops.
- The development Postgres left to write back when the kernel chooses, with `checkpoint_flush_after` and `bgwriter_flush_after` at 0, which wrote as much on a machine whose kernel starts writing at 128 megabytes of dirty pages.
- Tests that never wait for a drop. One thread drops the databases, and those that waited for it grew with the number of tests: measured, to 1,263 megabytes of data for 976 tests.

## Decision

- The tests' databases are on a Postgres server of the tests' own, which Compose runs with its data in memory, beside the development Postgres (TEST-05).
- Compose bounds what that server holds in memory at 2 gibibytes, and a test waits to create its database while more than 32 that earlier tests left are yet to be dropped, so what it holds doesn't grow with the number of tests (OPS-21).

## Consequences

- A run of the tests writes none of its databases to disk. Measured, a run of 977 integration tests took 213 seconds, and the server's data held 485 megabytes at most.
- The development database stays on disk, and survives its container's restart.
- A test may wait for the cleanup's next drop, but never for another test that is still running.
- The tests' databases go whenever their server's container stops, which costs nothing, since a test's database lives only as long as the test.

## Status

Accepted.
