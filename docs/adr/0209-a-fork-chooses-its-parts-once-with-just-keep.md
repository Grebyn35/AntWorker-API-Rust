# ADR-0209: A fork chooses its parts once, with `just keep`

## Context

A fork removes the optional parts that it doesn't need with `just remove`, before its first release. What makes a part removable stays in the fork afterwards: the markers on the lines of the parts that it kept, the tooling that reads `parts.yaml`, and CI's runs of removals that the fork will never make. A line of the fork's own code that names a part it kept fails `check-parts` until it carries that part's marker, though the fork will never remove the part.

The alternatives were:

- forks that keep the markers, the tooling and those runs for good;
- a fork that deletes them by hand, which nothing proves complete;
- one command that removes no part and only ends the removal, which leaves each fork two steps where it means one choice.

## Decision

A fork chooses its parts once, with `just keep <part>...`, which names every part that the fork keeps, one that creates workspaces among them (ARCH-07):

- it removes every other part as `just remove` does, and `removal`, a part of its own that holds what makes a part removable: `parts.yaml`, the tooling and the checks that read it, the architecture decision records (ADRs) of the decisions that only it needs, and the lines that carry its marker;
- it then takes every marker out of the files it kept;
- until then, `just remove` removes parts, and never `removal`;
- each run of `check-removable` runs `just keep` on its copy, a run that keeps every part among them, but one, which runs `just remove`, so that what each task leaves passes the checks.

## Consequences

- A fork that has chosen carries no marker, no tooling and no check of a removal that it will never make, and its code names the parts it kept as it names anything else.
- The lines that speak of removing a part are themselves a part's, so the same removal deletes them and the same checks prove that it found them all.
- A line that holds one of `removal`'s words carries its marker, or `check-parts` fails on it.
- After `just keep`, a fork can't remove another part with the template's tools: it chooses once.

## Status

Accepted.
