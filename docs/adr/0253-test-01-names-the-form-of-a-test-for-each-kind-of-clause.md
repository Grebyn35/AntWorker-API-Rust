# ADR-0253: TEST-01 names the form of a test for eight kinds of clause

## Context

The tests named by a behavior assert every clause of its statement (TEST-01), and a conformance review reads them for it. The rule gave the form of a test for two kinds of clause, a number and a named field. For the other kinds, each reviewer read a form of their own into the rule, such as a test that holds two of a kind for a clause about every one of it, and the findings of that kind grew as the tests were read again.

The alternative was to leave the forms to each reviewer's reading.

## Decision

TEST-01 says what asserting a clause is: a test that holds the case, reads its outcome and fails on another outcome. Its `review` item gives the form for eight kinds of clause, and the list is closed: a review asks no other form of a test. Beside a number's test at the number and one just past it, or one that moves the clock by it, and a named field's test of its value, the six are:
- a clause about every one of a kind, by a test that holds two;
- one limited to one owner, by a test that holds another owner's;
- an order, or which of two sources is read, by a test in which the other would show;
- one step before another, by a test that fails when the second comes first;
- a lock or a turn, by a test in which another party waits;
- a condition, by a test on each side.

The wording keeps the rule's meaning, so a test that met the rule before meets it as worded.

## Consequences

- Two readers of one test read it against the same forms.
- A clause that needs a form the list lacks waits for a change of TEST-01, through the standards README's Changing a rule, not for a reviewer's reading.
- A test can hold its forms and still pass under a change of the code that its behavior forbids: ADR-0254 probed the tests for such changes.

## Status

Accepted.
