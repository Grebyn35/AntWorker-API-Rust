# ADR-0089: A build warns of dead code, and `just lint` refuses it

## Context

Unused items are deleted (CODE-15). Code in progress holds items that nothing uses yet, such as a permission that a route will name, and a developer runs it meanwhile: `just dev` restarts the API on every change, and `just migrate` builds the binary. And an item that only the tests' features use is dead in the image, which builds without them.

The alternatives were:

- Denying `dead_code` in every build, which stopped `just dev` and `just migrate` on code in progress.
- One run of clippy over every target with every feature, which counts an item that only the tests' features use as used.

## Decision

A build only warns of `dead_code`, and `just lint` refuses it in two runs of clippy with `-D warnings`: one over the targets that the image builds, with their default features, and one over every target with every feature (CODE-15).

## Consequences

- Code in progress builds and serves, with a warning for each item that nothing uses yet.
- `just checks` and CI run `just lint`, so an item that the lint finds unused passes neither.
- An item that only the tests use is compiled only for them, or the first run of clippy finds it dead.

## Status

Accepted.
