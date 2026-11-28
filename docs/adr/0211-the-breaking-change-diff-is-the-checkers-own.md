# ADR-0211: The breaking-change diff is the document checker's own reading

## Context

Within `/v1` the API only grows (API-18), and an error's code never changes once a final release holds it (ERR-02). The committed OpenAPI document states what each operation takes and answers, so comparing it with the document of the last final release can show a change that a client built against that release would break on.

Two alternatives were considered:
- A tool for comparing OpenAPI documents, beside the checker. The tasks would have to pin and install it, and its idea of a breaking change isn't the one that API-18 and ERR-02 state, such as a code that keeps its status.
- A finding for every code that leaves an operation. A route that takes a request it used to refuse loses that refusal's code, which API-18 counts as growth, so this would refuse a change that the rule allows.

## Decision

`check-openapi` compares the committed document with the one that the last final release holds, operation by operation, by a reading of its own of the two, which the comment of `breaking` in `crates/xtask/src/openapi/breaking/mod.rs` states (API-18, ERR-02):
- Of a request's values, the committed document takes every one that the release's takes; of a response's, it says at least what the release's says.
- A status with which the release's operation answers a code stays that code's.
- A code that is gone from an operation is a finding only where the operation answers a code that the release's doesn't, since the two documents can't tell a code that changed from an error that is gone beside a new one.

A repository without a final release has nothing to compare.

## Consequences

- A change that breaks a client of the last final release fails a check before any release ships it, with the rules' own reading of what breaks.
- The diff reads the release's document from its tag, so a checkout that runs it needs its tags.
- A change that drops a code from an operation and adds another to it is a finding, though the diff takes either alone, so such a change goes out in two releases.
- What the documents don't hold, such as what a route does with a request it takes, stays with review (API-18).
- The reading refuses what it can't read of a schema, so a new form in the document can need a change of the checker.

## Status

Accepted.
