# ADR-0212: A final release needs its notes and its capacity

## Context

Forks diverge from the template and take its fixes by porting them by hand, so a release that a fork takes has to say what to port (DOC-11). A replica's capacity is measured before a release, since a release that serves less needs more replicas (OPS-16). Both are worth little unless a release can't go out without them, and the commit that asks for a release may reach `main` through a pull request as well as by a push of `just release`.

Two alternatives were considered:
- Notes and a measurement for every release, prereleases too. A prerelease is a version to try, which promises a fork nothing to port.
- A task that writes a release's section of the changelog itself. A request that reaches `main` through a pull request may hold another changelog than the one the task wrote, so the check would still be needed.

## Decision

Each final release has its section of `CHANGELOG.md`, with its upgrade notes and the lines that the two load tests end with, and `just release` and the run that releases each refuse a final release whose section, upgrade notes or capacity the changelog lacks, by what the doc comment of `lacks` in `crates/xtask/src/release/notes.rs` reads (DOC-11, OPS-16).

A prerelease needs no section: what it holds stays under `Unreleased` until the final release of its number (DOC-11).

## Consequences

- A fork finds, under each final release, what to port and the capacity that the release measured.
- A final release waits until its section holds the lines of both load tests.
- A prerelease goes out without notes or a measurement, so trying a version costs nothing more than asking for it.
- The check reads the section's form, not whether its notes are complete, which stays with review.

## Status

Accepted.
