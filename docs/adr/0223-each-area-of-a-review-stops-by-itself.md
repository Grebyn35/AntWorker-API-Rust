# ADR-0223: Each area of a review read in areas stops by itself

## Context

A review runs in passes over its scope, each pass two independent reviews whose findings are fixed before the next, and it stops at the first of the conditions that the standards README's "When the review stops" lists. When this was decided, a pass ended the review when it reported a `must-fix` finding tagged `regression`, or no fewer `must-fix` findings than the pass before. Those conditions had been applied only to scopes of a module or less.

The review of the whole codebase reads a scope that no one reviewer's agent holds, so it reads the scope in areas. One pass over it fixes many findings in many commits, so the next pass is almost sure to find a regression somewhere, and the conditions applied to the scope as one would end the review where most of it still gains.

Two alternatives were considered:
- The conditions for the scope as one, which would end the review on any regression in any part of it.
- Thresholds for the scope as one, such as the `must-fix` findings halved and at most a tenth of them regressions, which no record of earlier reviews could calibrate.

## Decision

A review that reads its scope in areas, as the review of the whole codebase does, applies the conditions of "When the review stops" to each area by itself (standards README, "Passes" and "When the review stops"):
- The areas are groups of the scope's files, set before the first pass, each file in one area, and a finding counts in the area that holds the file its defect is in.
- After each pass, an area whose findings hold no `must-fix` one is complete, an area whose `must-fix` findings are more regressions than other defects stops, with the resolutions for its remaining `must-fix` findings, and the next pass reads the areas that are left, each to its sixth pass at most.
- A fix that changes a file of an area that has ended is checked as a changed item, and the review is complete once every area has ended.

ADR-0227 records what the conditions are.

## Consequences

- The review goes on in the areas where it still gains, and an area that is done costs no more passes.
- The areas have to be set before the first pass, with each file of the scope in one of them.
- A regression that one area's fix brings into another counts in the area that holds its file, whichever area's fix caused it.
- An area that has ended is read by no further pass, so a later fix of one of its files gets a check of that change alone.

## Status

Accepted.
