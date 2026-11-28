# ADR-0220: Failed sign-ins match in their answer and hashing, not in time

## Context

A failed sign-in is to reveal nothing of whether an email has an account (SEC-05). Its answer and its password-hashing work, the work that takes it longest, can be the same either way. Its time as a whole can't: a failed sign-in of an account that exists records the failure in the account's log, in a write that commits before the answer (AUTH-005), and a sign-in for an email that no account holds has no log to write to.

The alternative was to move the failure's record off the answer's path, so that neither answer waits for a write. An answer could then leave before its failure is recorded.

## Decision

SEC-05 promises the same response and the same password-hashing work whether an email has an account, and so for the check of a password reset's code, not the same time: a failed sign-in of an account that exists commits the record of its failure before its answer, and the time of that write isn't hidden (SEC-05, AUTH-005).

## Consequences

- Neither a failed sign-in's answer nor the time of its hashing tells an attacker which accounts exist.
- The write of a failure's record is a difference in time that an attacker may measure, which the rule names rather than hides.
- Every failure that AUTH-005 records is recorded before its client hears of it.

## Status

Accepted.
