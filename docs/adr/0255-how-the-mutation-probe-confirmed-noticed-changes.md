# ADR-0255: How the mutation probe confirmed what it counted as noticed

## Context

The probe of ADR-0254 counted a change as noticed when a test failed under it. A change can leave something behind that fails a test whatever the changes after it are, such as a database: one runner's share of `platform`'s changes counted four as noticed that only a test failing on a database that a change had left behind noticed. A count taken as the tool gave it would have passed, as tested, code that no test holds.

Two alternatives lost: taking the tool's count as it was, and making every noticed change again, which would have doubled the runs.

## Decision

The probe counted a change as noticed only as far as a later check confirmed it:
- After each stage, the tests ran again on the code as it was, and a change that only a test failing there had noticed counted as unnoticed.
- A module's second run made again, beside its unnoticed changes, each change that one failing test alone had noticed, and each that outlasted its time with no test stalled, under a longer limit.
- A change that stopped a runner was tried by hand, alone.
- Before the probe ended, 30 of its noticed changes, drawn at random from every module's, were made again by hand, and each one's failing test was read for a failure that the change explains. One that wasn't would have sent every module's noticed changes to be checked so.

## Consequences

- The count of noticed changes leaves out failures that the code as it was also gave, at the cost of a second run of the changes that one failing test alone had noticed.
- Each of the 30 changes made again by hand failed for a reason that its change explains, so no module's noticed changes were checked again.
- The decision held for the probe alone, which has ended, and nothing of its workflow stays (ADR-0254).

## Status

Accepted.
