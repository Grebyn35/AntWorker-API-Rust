# ADR-0070: An error that only a subcommand reports carries no code

## Context

Every variant of an error that a route can answer has a stable code, which clients act on, and every code is in the catalog of the OpenAPI document (ERR-02, ERR-13). Some errors reach no client: those that stop a run of a subcommand, such as `seed`'s refusal outside development, which the subcommand writes for whoever ran it (OPS-03).

The alternative was to give those errors codes too, and exempt them from the document's catalog. The codes would be kept stable for no reader, since no client ever receives them, and ERR-13, which puts every code in the catalog, would need an exemption for them.

## Decision

An error that only a subcommand reports implements no `ErrorCode` (ERR-02). It is one of its module's errors (ERR-01), and the subcommand writes its message as a failure that ends it, in the format of OPS-03.

## Consequences

- The catalog stays complete: no code is exempt from it (ERR-13).
- An error of a subcommand has no code that a release must keep: what it says is its message.
- Review, not the compiler, keeps such an error from implementing `ErrorCode` (ERR-02), since what requires it is the conversion to a response.

## Status

Accepted.
