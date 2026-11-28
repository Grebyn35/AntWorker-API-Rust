# ADR-0197: The files bucket's client is the platform's own

## Context

The client of the files bucket came from a library, `object_store`, whose newest release required `chrono` and `humantime`, two crates that RustSec's notices name as unmaintained. `deny.toml` ignored the two notices by their IDs, a known gap against SEC-15 that was to close with a release of the library without them, or with another client (ADR-0173). No such release had come.

The alternatives were:

- waiting longer for that release;
- the client of the SDK of Amazon Web Services (AWS), `aws-sdk-s3`, whose release 1.161.0 locks 220 packages with its default features, `aws-lc-rs` among them, which `deny.toml` bans, since `rustls` uses the `ring` provider (SEC-16);
- a signature of S3's protocol built here, which SEC-16 forbids, since this codebase builds no cryptographic construction of its own.

The library also tried a failed call twice more within 2 seconds of the first.

## Decision

The client of the files bucket is `platform`'s own, `Storage`: `rusty-s3` signs each request of S3's protocol in its URL, with RustCrypto's `hmac` and `sha2`, and reads a listing's pages, and a `reqwest` client of the storage's own sends each request ([storage](../spec/platform.md#storage), PLATFORM-094, PLATFORM-101). `deny.toml` ignores no notice. The client sends each request once, whatever answers it: a wait before a second attempt would be one on the API's clock, inside a request's turn or a job's run, while a route's caller is told when to try again, and a job's next attempt tries again after its own wait. This supersedes ADR-0173.

## Consequences

- `chrono` and `humantime` leave the lock file with `object_store`, and no notice is ignored.
- An upload that meets a passing failure of the bucket's is sent again by its client, body and all.
- `platform`'s own code holds what the client checks of a key and of a listing's document, which PLATFORM-094 and PLATFORM-101 state.

## Status

Accepted.
