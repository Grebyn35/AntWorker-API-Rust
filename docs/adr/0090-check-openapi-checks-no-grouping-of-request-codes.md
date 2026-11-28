# ADR-0090: `check-openapi` checks no grouping of the request codes

## Context

The document gives every operation the codes that the pipeline answers there, the `request.` codes among them (ERR-13). Which operations list a code follows from what answers it: the cross-site check answers only a method that isn't safe, and a header's own codes only an operation that documents the header, such as `Idempotency-Key` or `If-Match`.

The alternative was a check that the operations of one access level, one safety and with a body or without list the same `request.` codes. It held only while every workspace route that takes a body also took an `Idempotency-Key`: it failed the first `PATCH`, which takes none, and it had to grow a dimension for each header that adds codes, a coarser copy of the rule that the generator already applies.

## Decision

`check-openapi` checks no grouping of the `request.` codes that operations list. The generator places each code by an exhaustive match over the request errors, which the compiler keeps complete as the errors change, and the test support checks every problem that a test receives against its route's codes in the document (API-17, ERR-13).

## Consequences

- A new request error needs a place in the generator's match, which the compiler asks for, and no check grows with it.
- A code that the generator places on too few operations shows as a test's problem that its route doesn't list, so it is found only where a test receives it.

## Status

Accepted.
