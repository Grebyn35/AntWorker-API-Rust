# ADR-0037: Postgres's protocol crates build its standard constructions

## Context

SEC-16 takes cryptography from vetted crates, RustCrypto's and `rustls` with its `ring` provider, and this codebase builds no primitive or construction of its own. Postgres's protocol has a construction of its own, the Salted Challenge Response Authentication Mechanism (SCRAM) over SHA-256. The database driver signs each connection in with it, and `bootstrap` sends each role's password as the verifier that the mechanism stores, so the clear text never reaches the server (platform spec, "Database roles"). The driver and `postgres-protocol`, which computes the verifier, each build the construction themselves, from RustCrypto's `hmac` and `sha2`, and neither is on the rule's list.

The alternative was to compute the verifier here, from RustCrypto's primitives. That would be a construction of this codebase's own, which the rule keeps out: a protocol's standard construction is safer in the crates that implement the protocol than rebuilt beside them.

## Decision

Crates that implement the Postgres protocol may build its standard constructions from the vetted crates' primitives: the driver's SCRAM-SHA-256 sign-in, and the verifier that `bootstrap` computes with `postgres-protocol` (SEC-16, PLATFORM-002).

## Consequences

- This codebase holds no SCRAM code of its own.
- The exception is named by the protocol, not by a crate: another crate that builds a construction needs SEC-16 to name it, as the rule names `totp-rs` for the one-time passwords of authenticator apps.

## Status

Accepted.
