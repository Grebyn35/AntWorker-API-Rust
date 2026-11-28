# ADR-0077: The smoke test of a new clone, platform by platform

## Context

A fork is meant to run with two commands from a clone, `just setup` and `just dev`, on Windows, macOS and Linux, with Docker available (OPS-20). Only a run of the two commands shows that they still work end to end, and the recipes for Windows, and the code compiled only for it, run nowhere else.

The alternatives were:

- Running the smoke test on every platform in every run of CI. A runner on Windows takes twice the minutes of one on Linux from a private repository's allowance, and what only Windows runs changes rarely.
- Running it on macOS too. GitHub's runners for macOS have no Docker, which `just setup` requires.

## Decision

- In every run of CI, on Linux, `setup-smoke` runs `just setup`, then `just dev` until the API it starts answers ready (OPS-20).
- Every week, on Windows, it runs `just setup` and a build of every target of the workspace ([ci.md](../operations/ci.md#the-pipeline)).
- macOS is left to review: it runs the recipes that Linux runs, which `check-shell` reads.

## Consequences

- A change that keeps `just setup` or `just dev` from bringing the API up on Linux fails the run of CI that holds it.
- A change that breaks only Windows is found within a week, by the scheduled run, rather than by the push that made it.
- Nothing runs the commands on macOS, so only review stands between it and a fault that Linux doesn't share.

## Status

Accepted.
