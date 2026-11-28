# ADR-0254: A one-time probe of the tests by mutation testing

## Context

A behavior's tests assert every clause of its statement (TEST-01), and a conformance review reads them for it. Reading the tests again kept finding tests that couldn't fail for a clause, and two reviewers of the same tests shared few of their findings, so a reading that found nothing said little.

Mutation testing reads the tests another way: a tool changes the code one small edit at a time, such as a `<` made `<=`, and runs the tests against each change, so a change under which every test passes points at code whose behavior no test holds. A sample of fifteen changes took 55 minutes and wrote 14.4 gigabytes on a development machine, so the 5,161 changes of the modules, the composition root and `platform` were run on CI's runners.

Three alternatives lost: another reading of the tests, for the reason above; leaving the tests as their review had left them; and probing only the code whose tests a reading hadn't found clean.

## Decision

Before the architecture decision records (ADRs) were written, the tests were probed once by mutation testing.
- A tool changed the code of every module, of the composition root and of `platform` one edit at a time, in CI, and ran the unit and the integration tests against each change. The end-to-end tests, which need a built image, it didn't run, and the checks' own code stayed out.
- The code of `accounts` ran first, to show what a change costs on a runner, and how much of a list changes no behavior, before the larger runs were sized.
- Each change that no test noticed got a test named by the behavior that it breaks (TEST-01); a run by hand against the end-to-end test of its behavior, where only such a test shows it; a record, in the message of the commit that worked its list, that it changes no behavior; or, where it showed code that no behavior asks for, the code went or its spec gained the behavior.
- Each module's code ran once, and once more for the changes that its list held. ADR-0255 says how a change counted as noticed.
- The probe ended with a conformance review of what it changed.

## Consequences

- The probe's workflow and its tool are no part of the template: they ran from branches of their own, deleted once the probe ended, and nothing of them stays in the repository.
- What stays is what the probe changed: tests named by the behaviors and rules that they prove, statements that the specs and rules gained where none said what a line of code does, and the removal of code that no behavior asked for.
- The probe covered the edits that the tool makes, on the code as it then stood. It doesn't show that the tests assert every clause: the end-to-end tests didn't run, and code written since wasn't probed.
- What the probe's work found beside its lists led to ADR-0256, ADR-0257, ADR-0258 and ADR-0259.

## Status

Accepted.
