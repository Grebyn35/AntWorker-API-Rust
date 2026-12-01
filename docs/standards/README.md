# Standards

The rules every module follows. Each rule has an ID, a statement a reviewer can answer yes or no, the reason for it, and how it is checked.

A review finding cites a rule ID from these files, a behavior ID from a module spec, or the section of `docs/architecture.md` it contradicts. A finding that cites none of them is a proposal, not a defect.

## Files

| Prefix | File | Covers |
|---|---|---|
| `ARCH` | [architecture.md](architecture.md) | Crates, module boundaries, layers, dependencies |
| `CODE` | [code.md](code.md) | Rust style, lints, naming, size, dependencies |
| `DOC` | [docs.md](docs.md) | Documents, comments, architecture decision records (ADRs), changelog |
| `ERR` | [errors.md](errors.md) | Error types, codes, propagation, logging of errors |
| `API` | [api.md](api.md) | The HTTP contract: paths, methods, bodies, errors, pagination, idempotency |
| `DATA` | [data.md](data.md) | Schema, migrations, database roles, tenancy, queries, transactions |
| `SEC` | [security.md](security.md) | Secrets, cryptography, authentication, authorization, outbound requests |
| `OBS` | [observability.md](observability.md) | Logs, traces, metrics, dashboards, alerts |
| `TEST` | [testing.md](testing.md) | What is tested, at which level, and how |
| `OPS` | [operations.md](operations.md) | Configuration, background jobs, runtime, CI, release, deploy, backups |

## Rule format

```
### ERR-04 Infrastructure errors stay in their adapter
The rule, stated so a reviewer can answer yes or no.
- Why: the reason, in one line, with the decision it comes from.
- Check: how it is enforced.
```

A `Check` line that names several kinds of check, or a check that covers part of the rule, may say what each covers in a list nested under it. The line itself names each kind of check that the list names, and cites the IDs whose tests prove the rule, where `check-test-map` reads them (TEST-01). The IDs of a case that the rule states on a line of its own may stand on that line instead, or on an item of the list that is a line of its own too, where the check reads no ID.

`Check` names the strongest enforcement available, in this order of preference:

| Check | Meaning |
|---|---|
| `compiler` | The code does not compile if the rule is broken |
| `clippy` | A configured lint fails CI |
| `ci: <task>` | A `just` task fails CI |
| `test` | A test fails |
| `review` | Only a reviewer can check it. Used when nothing above can |

[docs/operations/ci.md](../operations/ci.md) lists each `ci:` check that a rule names, with what it enforces (DOC-12).

## Reviews

A review checks a change or a module against these rules. It never asks for open-ended improvements, and its scope is never the whole codebase: a defect that is found outside a review is fixed as a defect, with its test (ADR-0227). A new module is reviewed once it is built, a change that proposes an ADR before the ADR is accepted (DOC-10), and any other change when the repository's owner asks for its review.

### Passes

A review runs in passes over its whole scope, or, where it reads the scope in areas, over the areas that haven't ended ([When the review stops](#when-the-review-stops)). Each pass is two independent reviews, by reviewers that use different models, read in different orders (one rule by rule, the other file by file), and don't see each other's findings. A pass's findings are the union of the two, with duplicates merged, and a finding is `must-fix` if either reviewer marks it so. The pass records how many findings each reviewer made and how many both made: when they share few, each one misses much, and more probably remains to find.

A review is recorded in an issue, which it opens with its scope, and with its areas where it reads the scope in areas (ADR-0264). Each pass is written there as it ends, before anything it found is fixed: its number, those counts, how many of its findings are `must-fix`, how many of those are regressions, and its outcome under [When the review stops](#when-the-review-stops). The commits that act on a pass are added to it once they exist, and their messages hold each finding, its verification and its resolution. The issue closes when the review is complete.

### Findings

- Each finding falls into a fixed category: a broken rule, a contradiction, a rule that can't be checked, a missing rule, or a reference that doesn't resolve.
- Each finding cites the statements involved, as above, and may name the decisions behind them.
- Each finding is marked `must-fix` or `should-fix`. A finding is `must-fix` when an implementer following the documents would build the wrong thing, or would find two rules impossible to satisfy together. In a review of code, a finding is `must-fix` when the code breaks a cited statement, or when two statements can't both hold for it.
- Each finding is tagged `regression` if a commit since the previous pass, such as its fixes, brought its defect in, or `found` if the defect was there before them, even where those commits changed the text or code around it.

### Fixing

- A fix rewrites the whole group of rules a finding touches, so they stay coherent with each other. It never patches a single sentence in isolation.
- A fix writes each fact in its home, and nowhere else (DOC-07).
- A fix for a defect that a check could have caught also adds that check, such as a clippy ban or a test, or proposes it. The next pass then doesn't have to look for that kind of defect again. A fix that neither adds nor proposes a check states, in the finding's resolution, why no check can cover the defect.
- A fix adds a new rule only when a `must-fix` finding requires one. Any other "missing rule" finding becomes a proposal, as in [Changing a rule](#changing-a-rule).

### When the review stops

The review stops at the first of these:
1. **A pass reports no `must-fix` findings.** That pass's `should-fix` findings are applied and checked one by one, without another full pass. The review is complete.
2. **A pass finds more regressions than other defects.** Of its `must-fix` findings, more are tagged `regression` than `found`.
3. **Six passes have run.**

The second condition ends a review whose fixes bring in more defects than its reviewers still find, since another round of fixes would do the same; a pass with as many findings of the one tag as of the other goes on (ADR-0227). How many `must-fix` findings a pass reports, against the pass before, ends nothing: two reviewers find different defects, so a count can rise while every fix holds. The third condition is the one that ends every review: a scope that still yields new `must-fix` findings after five rounds of fixes points at loose rules more than at its code, and the resolutions below settle what remains.

A review that reads its scope in areas, since no one reviewer's agent holds the scope, applies the three conditions to each area by itself (ADR-0223). The areas are groups of the scope's files, set before the first pass, each file in one area. A finding counts in the area that holds the file its defect is in: the code that breaks a statement, or the document whose statement says other than code that is right. After each pass, an area whose findings hold no `must-fix` one is complete, an area whose `must-fix` findings are more regressions than other defects stops, with the resolutions below for them, and the next pass reads the areas that are left, each to its sixth pass at most. A fix that changes a file of an area that has ended is checked as a changed item, as the last step below checks one. The review is complete once every area has ended.

If the review stops under 2 or 3, each remaining `must-fix` finding gets exactly one resolution. No further full pass runs.
- **Fix.** A defect in code is fixed, with a test that fails before the fix wherever a test can show it.
- **Decide.** A choice between valid designs is written up with its options and a recommendation, and decided as in [Changing a rule](#changing-a-rule). The decision becomes an ADR.
- **Prove.** A question about how something behaves is settled by a small throwaway test, and the rule is written from the result.
- **Defer.** A question that only building can settle is removed from the rule, which keeps only what is certain. The question goes into the open design questions of the spec it concerns, together with what will settle it.

The changed items are then checked one by one. The documents never state something known to be wrong: what is known to be wrong is fixed, decided, or listed as an open question with what will settle it.

## Changing a rule

1. Write a proposal: the rule, the reason, and the modules it affects.
2. Decide it:
   - The repository's owner decides a change to what the API guarantees: a capability, a guarantee that a rule or a behavior states, the security bar, the handling of personal data, or the licenses dependencies may use.
   - The developer making the change decides any other change, such as how code is written, tested, checked or documented, or new wording that keeps a rule's meaning. The commit message gives the reason.
3. Apply an accepted change in the commit that accepts it: rewrite the rule, and every spec and document it affects (DOC-07). Built code that doesn't follow the new rule yet is recorded as an issue (DOC-07). No document goes on stating a rule that has been replaced.
4. A change that reverses a decision gets a new ADR that supersedes the old one. A change of one point of a decision, which leaves the rest of it standing, gets a new ADR that names the old one and the point in its Context, and supersedes none: an ADR is superseded by one that replaces it (DOC-10).

A proposal that isn't decided at once waits as an issue for the next change that builds or changes code the rule covers, because that change has the evidence.

Rule IDs are never reused, so a retired rule leaves a gap in the numbering.
