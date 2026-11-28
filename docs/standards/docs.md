# Documentation and comment rules (`DOC`)

## Current state only

### DOC-01 Docs and comments describe the system as it is
A document or a comment says nothing of the system that it doesn't do, but in the plan for a part not yet built (DOC-07). No document or comment records what changed, what something replaced, what an earlier version did, who asked for it, or when it was written. An edit rewrites the text it affects so that it reads as if it had always said that: it adds no "update", "note" or dated paragraph, and strikes nothing through. History has its homes in DOC-07: the commit messages, the architecture decision records (ADRs) and `CHANGELOG.md`. The migration workspace is the exception: the tracker records the migration's progress (DOC-14), and the inventory describes the old codebase (DOC-13).
- Why: history goes stale, readers need the current state, not the path to it, and an edited document must read as one description (ADR-0027).
- Check: `ci: check-docs` flags the common markers, outside the changelog and the ADRs (`previously`, `no longer`, `used to`, `legacy`, `now uses`, and dates in comments, where a comment starts as the doc comment of `comment` in [`text.rs`](../../crates/xtask/src/text.rs) says), the history markers on each line of `openapi.json` too, which holds the strings of each route's `#[utoipa::path]`, as the line is written, its JSON escapes such as `\n` left as they are, plus `review`. The check also fails on a path to a Rust file, such as `events/hub.rs`, or a Rust file's name alone between backticks, such as `jobs.rs`, that names no file of the repository, and on a Rust file directly in `crates/app/src/composition/` that the layout of `app` in architecture.md doesn't name, as the doc of `composition` in [`listings.rs`](../../crates/xtask/src/docs/listings.rs) says it reads the layout. It fails too on a name that the list of `xtask`'s subcommands in [ci.md](../operations/ci.md) holds and `just/check.just` doesn't run through `xtask`, and on one that it runs so and the list lacks, as the doc of `subcommands` in `listings.rs` says it reads them.

## The documentation set

### DOC-02 Doc comments state what and the contract
A doc comment on a public item states what the item does and its contract: inputs, outputs, errors and invariants. It doesn't describe how the item is implemented.
- Why: callers need the contract. The implementation can change without the comment going stale.
- Check: `review`.

### DOC-03 Inline comments say only what the code can't show
An inline comment exists only where the reader needs something the code can't express, such as an invariant, a non-obvious constraint, or why the obvious approach is wrong. A comment that restates the code is deleted.
- Why: every comment that restates code is a second copy that drifts out of date.
- Check: `review`.

### DOC-04 No reviewer voice and no to-do markers
Comments don't appeal to authority ("industry standard", "best practice", "SOC 2 requires"), don't label fixes ("security fix"), and don't contain `TODO`, `FIXME` or `XXX`. Known work is tracked as an issue, and in the tracker while the migration runs (DOC-07). The inventory, which quotes another codebase, is exempt (DOC-13).
- Why: a comment explains the code. It doesn't argue for it or hold a backlog.
- Check: `ci: check-docs` for the markers, plus `review`.

### DOC-05 The documentation set is closed
These are the only documents:
- `README.md`: what the template is, and a quickstart.
- `CLAUDE.md`: the working rules for Claude Code.
- `SECURITY.md`: the disclosure policy.
- `CHANGELOG.md`: the release notes for forks.
- `docs/architecture.md`: the design, including the glossary.
- `docs/coverage.md`: the map from every foundational area to the rules and ADRs that cover it.
- `docs/standards/`: these rules.
- `docs/spec/`: one file per module.
- `docs/adr/`: decision records.
- `docs/operations/`: CI, release, deploy, backups, observability, the metric catalog, runbooks, the threat model, and the map of the security bar's requirements.
- `docs/guides/`: starting a product from the template, and adding a module.
- `.claude/`: the Claude Code agent and skill definitions, including the conformance reviewer (ADR-0027).

A new kind of document needs a rule change.
- Why: every fact has one home, so nothing is duplicated and nothing drifts (ADR-0027).
- Check: `ci: check-docs` (no Markdown files outside these locations, except the migration workspace in DOC-13).

### DOC-06 Docs are written for a developer new to the codebase
Each technical term is defined in the glossary or in the sentence where it first appears. An acronym is spelled out where a document first uses it: it stands alone in parentheses right after the words it abbreviates, as in "Simple Mail Transfer Protocol (SMTP)", or those words stand in parentheses right after it, or after the hyphenated name it starts. The glossary lists the exceptions: the acronyms a developer is assumed to know, and the names written in capitals, such as SHA, each of which a document uses. The same term is used throughout (CODE-11).
- Why: the reader is often someone who forked the template yesterday.
- Check: `ci: check-docs` (where each acronym is first used, outside the migration workspace, and that a line of a document other than the glossary's list uses each word that the list names, as the doc of `crates/xtask/src/acronyms.rs` says), plus `review`.

### DOC-07 A fact lives in one place
Each kind of fact has one home, listed below. A fact is written in its home as soon as it is known, and every other mention links to it or cites its ID instead of restating it. The threat model restates a behavior's number beside the ID that holds it, where a row says how large a mitigation is. A rule may restate one beside its ID too, as DATA-19 restates AUDIT-005's 90 days. A spec may give a setting's range and default beside its name, where they bound what the spec states, as PLATFORM-014 gives `JOB_DEAD_LETTER_RETENTION_DAYS` (1 to 365, default 14).

| Fact | Home |
|---|---|
| A rule every module follows | its rule in `docs/standards/` |
| What a module guarantees | a behavior in the module's spec |
| How a module meets its behaviors, and the plan for a part not yet built | the Design section of the module's spec |
| A question only building can settle | the Open design questions of the module's spec |
| How the parts fit together, and what a term means | `docs/architecture.md` |
| A decision between valid designs | what it settles goes into the rules and specs it settles, and its record into an ADR (DOC-10) |
| Why a change was made, and the evidence behind it | the commit message, and the description of the pull request that brings it |
| What a release changes, and what a fork ports from it | `CHANGELOG.md` (DOC-11) |
| A working rule for Claude Code sessions | `CLAUDE.md` |
| How to operate the system: CI, releases, deploys, backups, dashboards and alerts | `docs/operations/` |
| How to carry out a task, such as adding a module or renaming a fork | `docs/guides/` |
| A setting, with its type, default and meaning | `.env.example` for the API's, and `deploy/settings.env.example` for the reference deployment's (OPS-02) |
| What a public item does | its doc comment (DOC-02) |
| What the code can't show | an inline comment (DOC-03) |
| Known work, and built code that doesn't follow a rule yet | an issue (DOC-04); while the migration runs, the tracker (DOC-14) |
| A number a tool computes, such as how many tests prove behaviors | no document: the tool reports it |

- Why: a fact written in two places drifts apart, and a reader can't tell which copy is true. A fact written anywhere but its home is missed by whoever reads the home (ADR-0027).
- Check: `ci: check-docs` (the formats that DOC-08 and DOC-14 fix, and a row in each of the accounts spec's two tables of the personal data contracts for each contract that the composition root registers, and for no other), plus `review`.

### DOC-08 Documents keep their format
- A spec has the sections that the [spec README](../spec/README.md#sections) lists, in that order, and no others, and none of them is empty: one with nothing in it reads "None.".
- Every table of behaviors has the columns `ID`, `Behavior`, `Rules` and `Test prefix`. A behavior's ID starts with its module's name in capitals, and its test prefix is the ID in lowercase, with `_` in place of `-` and after the number, such as `workspaces_005_` for `WORKSPACES-005`.
- A spec's retired IDs are named in one line at the top of its Behaviors, `ID 009 is retired.` or `IDs 014 and 015 are retired.`, which no behavior of the spec takes, and every number from 001 to the highest that the spec names is a behavior's or retired ([spec README](../spec/README.md#ids)).
- The spec README's index links every spec.
- A module's spec lists, in its Routes table, each operation that `openapi.json` documents for the module, with its access level. Each operation names its module as its first tag. Once the module is built, its Routes table lists no operation the document lacks; until then, the table is the plan.
- A rule follows the format in the [standards README](README.md#rule-format): a heading with its ID and its name, the statement, a `Why` line, and a `Check` line that starts with one of the kinds of check the README lists, after which only the items of a list nested under it follow. Its ID starts with the prefix the README gives its file.
- Every table in a document, a block of lines whose first character other than whitespace is `|`, has a delimiter row under its header, and a blank line after it unless it ends the document. Every row, the delimiter row among them, has as many cells as the header: one pipe at each end of a row bounds it, and a pipe that follows a backslash belongs to its cell. Outside the migration workspace, the specs and the changelog, a table has a row under its delimiter row, and a heading has a line of text under it before the next heading of its level or a higher one.
- Why: every document of a kind reads the same way, and an edit that changes a document's shape fails CI instead of waiting for a reader to notice (ADR-0027).
- Check: `ci: check-docs`, which also reads the `tag` of each `#[utoipa::path]` under `crates/app/src/modules/<module>/` and fails unless it is `<module>`, plus `review` (a spec lists the routes its module serves outside `openapi.json`, such as the health probes).

### DOC-15 Sentences, paragraphs and cells are bounded
A sentence of a document holds at most 100 words, a paragraph or an item of a list at most 300, and a cell of a table at most 200: each paragraph of an item, and its text before and after a list nested in it, is held to the bound alone. The doc comment of [`words.rs`](../../crates/xtask/src/words.rs) says what the check counts as a word, as a sentence, and as each of those blocks. The migration workspace is exempt (DOC-13).
A line that holds only a part's marker ends no paragraph for the check: it goes when a fork chooses its parts (ARCH-07), and the lines around it are one paragraph from then on. <!-- part: removal -->
- Why: a reviewer answers a statement one guarantee at a time, and a reader new to the codebase holds only so much of a sentence; a bound that a check holds every document to has each place over it split, where a reader's taste would choose some (ADR-0217).
- Check: `ci: check-docs`.

## Specs, ADRs and the changelog

### DOC-09 Every spec behavior has an ID and a test
Each behavior in `docs/spec/<module>.md` has an ID (for example `WORKSPACES-005`), a statement, and at least one test named by that ID (TEST-01). While the migration runs, specs are written ahead of their code, so a behavior that no test proves is reported instead of failing the check.
- Why: the spec, the tests and review findings all refer to the same IDs.
- Check: `ci: check-test-map`.

### DOC-10 ADRs are immutable once accepted
An architecture decision record (ADR) records one decision between valid designs: why it was needed, what was decided, and what follows from it. `ADR-NNNN` is the file `docs/adr/NNNN-<slug>.md`, whose first line is `# ADR-NNNN: ` and its title, and whose sections are Context, Decision, Consequences and Status, in that order. A new decision takes the number after the highest that an ADR has, and documents and comments cite it by its ID, `ADR-` and that number's four digits. Its status reads `Proposed.` while its text is reviewed, which is when it is corrected as any document is, then `Accepted.`, or, once a later ADR replaces it, `Superseded by ADR-NNNN.`, with that ADR's number. Once accepted, only its status changes, and only from `Accepted.` to superseded, and the ADR is neither deleted nor renamed. It then records what held when it was accepted, so the other rules of this file bind it no more: the IDs and links that it cites may have gone since, and a bound on its words may have changed (ADR-0263).
- Why: the decision record stays a true record of what was decided and why. Its status is in its file, so a repository made from the template, which holds none of its history, reads the same records as accepted as the template does.
- Check: `ci: check-docs` (the format, and that each ADR that the newest final release holds keeps its text and its status there, but for a change from `Accepted.` to superseded, as the doc of [`adrs.rs`](../../crates/xtask/src/docs/adrs.rs) says), plus `review` (what each section holds, that a new ADR takes the next number, and that an accepted ADR that no final release holds changes only its status).

### DOC-11 The changelog serves forks
`CHANGELOG.md` follows the Keep a Changelog format. Each final release has a section, whose upgrade notes tell a fork what to port, and in which security fixes are marked. What a prerelease holds stays under the changelog's `Unreleased` until the final release of its number. `just release`, and the run that releases, refuse a final release whose section, upgrade notes or capacity (OPS-16) the changelog lacks; the doc comment of `lacks` in [`notes.rs`](../../crates/xtask/src/release/notes.rs) says what they read of it.
- Why: forks diverge, and porting by hand is how they receive fixes (ADR-0029, ADR-0212).
- Check: `test` (what a release refuses of the changelog), plus `review`.

### DOC-12 Links and IDs resolve
Every link in the docs, and in a Rust file's doc comments, resolves, to one heading where it names an anchor, so no two headings of a document share their text, but in `CHANGELOG.md`, whose sections each repeat the headings that Keep a Changelog gives a release (DOC-11), and whose repeated headings no link names. Every rule ID, behavior ID or ADR ID cited in a document, comment or test exists, and so does the ID whose test prefix a document or comment cites, such as `workspaces_005_`. An accepted ADR is exempt, as DOC-10 says. The inventory, whose IDs are its own (DOC-13), is exempt from the IDs and from the headings' texts, while its links resolve. The tests of the checks in `crates/xtask/` are exempt from the links and the IDs both, since their documents and code, links among them, are made up for a check to read, and name files and modules that no repository need have. Every CI check a rule names is listed in the table of checks in `docs/operations/ci.md`, or, while the migration runs, in the tracker's CI checks, and the row of a check in that table lists among what it enforces each rule whose `Check` names it, as the doc of [`enforced.rs`](../../crates/xtask/src/docs/enforced.rs) says which names count.
- Why: a broken reference is a silent lie.
- Check: `ci: check-docs`, which reads a file's comments where the doc of `comment` in [`text.rs`](../../crates/xtask/src/text.rs) says it finds them, plus `ci: check-doc-links` (a doc comment's link to an item of the code, which rustdoc resolves). Nothing checks a link to another site.

## The migration workspace

### DOC-13 Docs describe only this codebase
Documents and comments describe only this codebase. The one exception is the migration workspace:
- `docs/inventory/` describes the old codebase, quotes it, and numbers its entries with IDs of its own, so `check-docs` reads neither its IDs nor its markers (DOC-01, DOC-04, DOC-12). It cites a decision by `D` and a number, which no other document or comment does: they cite its ADR (DOC-10).
- `docs/MIGRATION.md`, the tracker, records the migration (DOC-14).
- Neither is held to the bounds on a document's words (DOC-15).
- `CLAUDE.md` may point to the inventory, so a session can look up old behavior.
- `docs/standards/docs.md`, which holds this rule, names the inventory and what it describes.
- The `conformance-review` skill in `.claude/skills/` reads the inventory's `decision-trace.md`, so the review of a build-order part first settles the commitments the trace gives that part.

When the migration completes, the workspace is deleted, and these exceptions with it.
- Why: a fork's developers never saw any other codebase, so references to one mean nothing to them.
- Check: `ci: check-docs` (known names of other codebases, in any file but the migration workspace, and the phrases that name one and a path into the inventory, in any file but the places above, each outside a Rust file's code, which names what a check checks; and, outside the inventory, a `D` and the digits after it, with no ASCII letter, digit or `_` on either side, in a document's line or a comment, where DOC-12's Check finds one, outside a check's own tests), plus `review`.

### DOC-14 The tracker holds status, not content
While the migration runs, `docs/MIGRATION.md` records its progress, which DOC-01 otherwise forbids. It holds status and pointers. Every other fact lives in its home (DOC-07). Its sections, in this order:
1. **Current work.** The next step, and the decisions that wait on the owner. At most 200 words. A session rewrites it, and never appends to it.
2. **Build order.** The steps, and what each one builds.
3. **Foundation.** Each part that isn't a module, with its decisions and the step that builds it.
4. **Modules.** Each module's stages.
5. **CI checks.** Each check a rule names, with the step that builds it.
6. **Known gaps.** Each rule or behavior that built code doesn't follow yet, with the step that closes the gap.
7. **Rule proposals.** Each proposal that waits, with the step that decides it ([Changing a rule](README.md#changing-a-rule)).
8. **Conformance reviews.** One row per pass, with its counts, its outcome and the commits that acted on it, and, for a review that reads its scope in areas, a table of the areas, each with its files, its `must-fix` findings in each pass and its state. The details are in those commits' messages.

When the migration completes, the tracker and this rule are deleted.
- Why: every session edits the tracker. A fixed shape keeps it a status board, so a decision reaches its home instead of waiting in the tracker where the rule's readers never look (ADR-0027).
- Check: `ci: check-docs` (the sections, in order, and the length of Current work), plus `review`.
