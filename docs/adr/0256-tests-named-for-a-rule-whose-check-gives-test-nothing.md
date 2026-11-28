# ADR-0256: A test named for a rule needs a Check line that admits it

## Context

A rule's tests prove what its `Check` line gives to `test` (TEST-01), and `check-test-map` failed a rule whose line gives `test` something that no test is named for. Nothing read the other side: a test named for a rule whose line gave `test` nothing proved something that the line didn't name, and reviews kept finding such lines.

Two alternatives lost. Leaving each such line to review found them one review at a time. Telling which check a test of `xtask` is of would need a file that says so, and none does.

## Decision

`check-test-map` fails on a test whose name starts with the ID of a rule whose `Check` line holds no `` `test` ``, but a test under `crates/xtask/` where the line names a `ci:` task, and an end-to-end test where it names `ci: e2e`, as the doc of `crates/xtask/src/test_map/rules.rs` says (TEST-01). Which tests prove the rule's words stays review's.

## Consequences

- A test named for a rule, outside `crates/xtask/` and the end-to-end tests, stands beside a `Check` line that gives `test` something, so the line's reader learns that such tests prove the rule. The check's first run found sixteen tests of seven rules, whose lines then gave `test` what those tests prove.
- A test of `xtask` named for a rule passes the check whenever the rule's line names any `ci:` task, whichever check the test is of, and so does an end-to-end test wherever the line names `ci: e2e`.

## Status

Accepted.
