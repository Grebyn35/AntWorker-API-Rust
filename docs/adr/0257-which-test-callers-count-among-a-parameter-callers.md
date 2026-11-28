# ADR-0257: Which callers in the tests count among a parameter's callers

## Context

A parameter to which every caller gives the same value is deleted, with the branches that only another value reaches, but where CODE-15 excepts it. A test that calls an item that code outside the tests also calls may give the parameter another value, so whether its call counts decides whether the parameter stays.

Two alternatives lost. Counting every caller in the tests would keep a parameter that only the tests vary. Counting none would delete a parameter through which a test gives a stand-in, such as its clock.

## Decision

Of an item that code outside the tests calls, a caller that only the tests compile counts among a parameter's callers only where it gives a stand-in that TEST-04 lists, such as a test clock, or a watcher of the test's own that TEST-07 names (CODE-15). So these stay:
- the reading that `watch_reading` in `crates/platform/src/telemetry/process.rs` takes, which a test gives as a fake of the kernel's report of the process's resident memory;
- the `recorded` that `watch_delay` in `crates/platform/src/jobs/mod.rs` takes, through which a test reads its own watcher's records.

## Consequences

- A test keeps a parameter by varying it only through a stand-in or a watcher that the testing rules already allow.
- Outside CODE-15's exception, a parameter that only the tests vary for any other reason is deleted, with the branches that only their values reach.

## Status

Accepted.
