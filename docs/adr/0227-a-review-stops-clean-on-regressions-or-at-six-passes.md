# ADR-0227: A review stops clean, on more regressions, or at six passes

## Context

A review runs in passes, each two independent reviews by reviewers that read in different orders and don't see each other's findings, and each finding is tagged `regression` when a commit since the pass before brought its defect in, or `found` when the defect was there before. Under ADR-0225, a pass made no progress, and ended the review, when it reported at least as many `must-fix` findings as the pass before, and in a review read in areas each area stopped so by itself (ADR-0223).

Two reviewers find different defects, and when they share few of their findings, each misses much. So a pass's count can rise while every fix of the pass before holds: in a review read in areas, areas whose earlier pass had found at most two `must-fix` findings stopped when the next found as many or more, though most of the new findings were defects that the earlier pass had missed, not defects that its fixes brought in.

Two alternatives were considered:
- The condition of ADR-0225, kept as it was.
- A definition of `must-fix` by kinds of finding, with only those counted. It would have changed the measure in the middle of a review.

## Decision

A review stops at the first of a pass without `must-fix` findings, a pass whose `must-fix` findings are more regressions than defects that were there before, and its sixth pass; how many `must-fix` findings a pass reports against the pass before ends nothing (standards README, "When the review stops"). A review read in areas applies the three to each area (ADR-0223).

What a `must-fix` finding is stays as the README's "Findings" defines it.

The whole codebase is reviewed once. After that review, a review's scope is a change or a module, whose `must-fix` findings it has fixed as any review does, and a defect found outside a review is fixed as a defect, with its test (standards README, "Reviews").

## Consequences

- A review ends when its fixes bring in more defects than its reviewers still find, since another round of fixes would do the same; a pass with as many of each goes on.
- A review whose reviewers keep finding defects that were there before goes on, to its sixth pass at most, which bounds its cost, and the resolutions of "When the review stops" settle what remains then.
- A count that rises because a pass's reviewers read differently ends nothing.

## Status

Accepted.
