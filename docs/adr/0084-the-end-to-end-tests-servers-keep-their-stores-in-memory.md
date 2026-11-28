# ADR-0084: The end-to-end tests' servers keep their stores in memory

## Context

Each end-to-end test runs the deployment on a server of its own, a Docker in a container, whose store holds the images it pulls and the deployment's data (TEST-03, [ci.md](../operations/ci.md)). On disk, those stores wrote about 85 gigabytes in a run of the suite, and with the builds a machine that ran the suite every day wrote terabytes in a few days, until a hosting provider limited its writes. A store in memory writes next to nothing to disk, if the memory that the servers take is bounded.

The alternatives were:

- Stores on disk, with those writes.
- Servers reused between tests, which pull each image once but still write each deployment's data, and carry one test's state into the next.
- Stores in memory without limits, which ran a machine out of memory.

## Decision

- The servers keep their Docker stores in memory, and the managed databases' servers their data, each server under a memory limit of its share, which Docker enforces on its processes together.
- The suite runs as many servers at once as the memory that the machine running Docker has available holds, beside the reserve of the heavy turn, which one deployment whose telemetry runs on its server holds at a time. A test takes every share it needs at once, and then the heavy turn if it needs it (TEST-06).
- A machine without room for the two shares that a test of two servers takes keeps the stores on disk, and the heavy turn then bounds the disk that the suite takes.

## Consequences

- A run of the suite writes next to nothing to the disk of the machine that runs it.
- A machine runs as many servers at once as its memory holds, which can be fewer than it would run with stores on disk, so a run can take longer.
- Every wait for a turn ends: the only test that waits while it holds a turn waits for the heavy turn, whose holder waits for nothing.
- A test on whose server the memory limit ended a process fails, saying that the limit that `crates/app/tests/e2e/memory.rs` sets ended it.

## Status

Accepted.
