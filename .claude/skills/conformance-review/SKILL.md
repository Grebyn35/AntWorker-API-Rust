---
name: conformance-review
description: Runs a conformance review of a scope (a module or a change) from its first pass to its end, under the procedure in docs/standards/README.md. Each pass is two independent reviewers, whose findings are verified, merged and recorded in the review's issue before anything is fixed. Use it when the standards README's "Reviews" says a review is due, and whenever one is asked for.
argument-hint: "[scope]"
---

# Conformance review

One review, from its first pass to its end. "Reviews" in `docs/standards/README.md` defines what a pass, a finding and the end of a review are; this file says how to carry one out. Read that section in full before the first pass, and apply it as written. Point reviewers to it; never restate it in a reviewer's brief.

The caller states the scope. Without one, ask the owner.

## Before the first pass

1. Pin the scope: the files in it, and each file left out with its reason, such as code that a change under way rewrites.
2. Make CI pass: `just checks` before the pass starts, and the run of the pushed commit, which may end while the reviewers read. Reviewers skip what CI enforces, so it has to hold: a failure it reports is fixed once both reviewers have reported, before the pass is recorded.
3. Fix the defects already known in the scope, so the reviewers see fixed code.
4. List what reviewers don't report again: each open issue of built code that doesn't follow a rule yet, and of a proposal that waits, with the findings it covers.
5. For a scope that no one agent holds, set its areas: groups of its files, each file in one area, each of a size that one agent reads whole. Check with a script over the tracked files that each file of the scope is in one area. The README's "When the review stops" then applies to each area by itself.
6. Open the review's issue, as the README's "Passes" says: the scope, each file left out with its reason, and the areas that step 5 set, each with its files.

## Each pass

1. **Launch two reviewers at once,** as background agents, each with its model passed explicitly. Use the `conformance-reviewer` agent type when it is listed. A session started outside the repository doesn't list it; then use a general-purpose agent told to read and follow `.claude/agents/conformance-reviewer.md`. Never use a fork: a fork inherits this conversation, and the reviewers must be independent.
   - Reviewer A: model `opus`, reading rule by rule.
   - Reviewer B: model `sonnet`, reading file by file.

   Each gets the scope, the pass number, its reading order, the list from step 4 of "Before the first pass", and, from the second pass on, the commits that fixed the previous pass. Tell each: "Make no web requests, and put no email address, name or other personal information in any request, header or URL." Neither sees the other's report.
2. **Wait for both reports,** and change no tracked file until both are in: the reviewers read the working tree, so a change under one of them changes what it reviews. Then verify every finding before accepting it: read the statement it cites, and the code at the line it points to. Drop a finding only for a reason you write down, such as the statement not saying that, the code not doing that, or a listed item resolving it. Try each proposal that says how code in scope could break a statement, with a test where one can show it: one that fails is a defect, fixed with the pass's findings, and named in the fixing commit's message.
3. **Merge.** Findings that cite the same statement about the same code are one finding. Count A's findings, B's, and the ones both made. A finding is `must-fix` when either reviewer marked it so and it survived verification.
4. **Record the pass** as a comment on the review's issue, before changing any code: its number, A's count, B's and the count that both made, how many findings are `must-fix`, and how many of those are regressions. Its result is the outcome under "When the review stops": `next pass`, `clean`, `stopped: regressions` or `stopped: six passes`. Once the pass is acted on, the commits that acted on it are added to the comment, and their messages hold the details: each finding, its verification and its resolution.
5. **Act on the outcome:**
   - `next pass`: fix each finding, or turn it into a proposal as the README says. A code fix comes with a test that fails before it and passes after it, wherever a test can show the defect. Run `just checks`, commit, push, and start the next pass with those commits as its baseline.

   A commit that acts on a pass names in its message each test it deletes or renames, with the test that proves its behavior now, since no check sees a clause lose its only test.
   - `clean`: apply the `should-fix` findings one by one, and check each. The review is complete.
   - `stopped: regressions` or `stopped: six passes`: give each remaining `must-fix` finding exactly one of the README's resolutions, and check each. The review is complete.

## A review in areas

Where step 5 of "Before the first pass" set areas, each pass goes as above, with these differences:

- Reviewer B reads each area with an agent of its own, and reviewer A reads rule by rule, in slices of its own, across the areas. From the second pass on, both read only the areas that haven't ended.
- Each finding is recorded with its area, as the README says which area a finding counts in.
- The pass's comment holds the counts of the pass as a whole, and reads `next pass` while an area is left. It holds each area's state after the pass too: its `must-fix` findings, and `next pass`, `clean`, `stopped: regressions` or `stopped: six passes`.
- Act on each area by its own outcome, as step 5 of "Each pass" says for a review.
- A fix that changes a file of an area that has ended is checked by itself before its commit, against the statements that the change touches.

The review is complete once every area has ended. Its last comment then reads `clean` when every area ended `clean`, and otherwise `stopped`, with the number of areas that ended each way.

## When the review is complete

1. The last pass's comment reads `clean` or `stopped`. A review never ends on `next pass`.
2. For a change that proposes an architecture decision record (ADR), set the ADR's status to `Accepted.`, and the status of each ADR that it replaces to `Superseded by` it, in one commit (DOC-10).
3. Report to the owner:
   - each pass's counts;
   - each `must-fix` finding and its resolution;
   - the decisions that need the owner;
   - an estimate of the problems still unfound, from the last pass: (A + 1) × (B + 1) / (both + 1) − 1, minus the A + B − both findings made.

   A review that stopped without a clean pass says so plainly.
4. Run `just checks`, commit and push, and watch the CI run to its end. Then close the review's issue.
