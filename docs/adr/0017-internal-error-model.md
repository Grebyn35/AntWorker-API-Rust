# ADR-0017: Internal error model

## Context

ADR-0008 fixes what an error looks like on the wire. How errors move through the code decides whether that holds: a database error that reaches a handler can leak its message, or decide a status that it shouldn't, a business rule that shares a code with malformed input can't be told apart by a client, a constraint's violation becomes a 500, and an error logged at every layer it passes through is logged many times, at levels that mean nothing.

The alternative was one error enum for the whole API. It is simpler at first, but it grows into one large type that couples every module to every other, and no module's failures can be read in one place.

## Decision

- Each module defines one error enum, in its `error.rs`, with variants named in domain terms (ERR-01), and converts another module's errors into its own, so no module returns another's error type (ERR-06).
- The errors of the libraries that reach other systems never leave their adapter, which turns each into a domain outcome or into an internal error that keeps its cause for the logs only (ERR-04). A repository maps each constraint it relies on to a named outcome, and one it doesn't map is internal (ERR-05).
- Every error that a route can answer has a stable code and one category (ERR-02), and the category alone sets the HTTP status, from the table that ERR-03 gives.
- One function turns every error into its response (ERR-07), and every code is in the catalog of the generated OpenAPI document (ERR-13).
- An error is logged once, where it is handled (ERR-10), and an error that the code ignores goes through `platform::errors::ignore`, which logs and counts it (ERR-11).
- Clippy denies `unwrap`, `expect` and panics outside tests (CODE-03), and a catch-panic layer turns a panic in what it wraps into the response of an internal error (ERR-12).

## Consequences

- A handler can't return a database error, and the same kind of failure always gets the same status.
- A client acts on a code that never changes once it is in a final release, and finds every code in the document.
- Each call into another module costs a conversion of its error, in a `From` or at the call site.
- A failure leaves one log entry, at a level that means something, and every ignored error is visible in the logs and in a metric.

## Status

Accepted.
