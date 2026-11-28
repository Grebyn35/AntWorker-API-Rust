# ADR-0225: A regression alone ends no review

## Context

A review runs in passes, and each finding of a pass is tagged `regression` when a commit since the pass before, such as its fixes, brought its defect in, or `found` when the defect was there before them. The standards README's "When the review stops" ended a review at the first of a pass without `must-fix` findings, a pass that made no progress, and the sixth pass. A pass made no progress when it reported at least as many `must-fix` findings as the pass before, or one `must-fix` finding tagged `regression`.

The record of earlier reviews showed what the regression clause did. Of the 57 reviews that had stopped for no progress, the regression alone had stopped 35, whose `must-fix` findings had fallen from 281 to 115 in all, 61 of the 115 regressions. So the clause mostly ended reviews that still gained, and left their last fixes, of which about one in five had brought a defect in, read by no pass.

Two alternatives were considered:
- One regression ending the review, as the rule stood.
- A share of regressions that ends the review, which no record could calibrate.

## Decision

A `must-fix` finding tagged `regression` ends no review by itself: a pass makes no progress when it reports at least as many `must-fix` findings as the pass before, those tagged `regression` among them. A regression counts as any other finding. In a review read in areas, each area stops so by itself (ADR-0223).

## Consequences

- Fixes that bring in as many defects as they resolve still end the review.
- A review whose count falls goes on, to six passes at most, so that it ends, where it can, on a pass that read its last fixes.
- The count against the pass before stays the one measure of progress, so a pass whose count doesn't fall ends the review, or the area, whatever its findings are.

## Status

Superseded by ADR-0227.
