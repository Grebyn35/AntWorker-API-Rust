# ADR-0173: `just deny` ignores two notices that crates of the bucket's client are unmaintained

## Context

SEC-15 fails the checks on every advisory that RustSec publishes against a locked dependency, and `deny.toml` holds it to that. RustSec published two notices, `RUSTSEC-2026-0543` and `RUSTSEC-2026-0542`, that `chrono` and `humantime` are unmaintained, with no version that fixes them. Both crates reached the API only through `object_store`, the client of the files bucket, whose newest release, 0.14.2, required both. So `just deny`, and with it `just checks` and CI's `deny` job, failed on every commit.

Two alternatives lost:

- Replacing the client at once, with another client's dependencies to vet against CODE-12 and SEC-16 before any other work.
- Leaving `deny` failing, which no release passes, and which hides the next advisory.

## Decision

- `deny.toml` ignores the two notices by their IDs, each with its reason: neither reports a vulnerability, and a vulnerability found in either crate is an advisory of its own, with its own ID, which still fails the check as SEC-15 says.
- SEC-15 stays as it is, and the two entries are a known gap against it, which a release of `object_store` that requires neither crate closes, or else another client of the bucket.
- The entries belong to the files part, so a fork without uploads keeps neither, and the two crates leave its lock file with the client.

## Consequences

- `deny` passes again, and fails on the next advisory, whatever crate it names.
- A vulnerability that either crate gets later still fails the check.
- The ignored notices stay a gap against SEC-15 until the client changes.

## Status

Superseded by ADR-0197.
