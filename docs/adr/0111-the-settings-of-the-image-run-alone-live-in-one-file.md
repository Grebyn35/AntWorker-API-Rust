# ADR-0111: The settings of the image run alone live in one file

## Context

Two runs start the image's `serve` alone, outside a deployment, each with the settings that `serve` requires: the end-to-end tests of the image, which CI runs on every push, and the replica that `just load-test` measures, which runs before each final release (OPS-16). Each held its own list. A setting that `serve` came to require reached the tests' list as soon as CI failed without it, while the replica's list could lack it unseen until the next load test.

The alternatives were:

- running the replica in CI, which holds the machine and the observability stack for minutes, to check a list;
- a test that compares the two lists, which keeps both, and adds code to watch them.

## Decision

The settings that `serve` requires of the image run alone, and that none of its runs varies, live in one file, `crates/app/tests/e2e/image.env`. The image's end-to-end tests read it when they are built (`crates/app/tests/e2e/image.rs`), and the load test's replica reads it from the repository (`crates/xtask/src/load/replica.rs`); each adds the settings of its own, such as its databases'.

## Consequences

- CI's tests of the image fail on a setting that `serve` comes to require until it is in the file, and the load test's replica takes it with them.
- A test of the replica's settings reads the file where the replica reads it, and finds settings there.
- A setting that only one of the runs needs stays in that run's own code.

## Status

Accepted.
