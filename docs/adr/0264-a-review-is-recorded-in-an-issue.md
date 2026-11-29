# ADR-0264: A review is recorded in an issue

## Context

A review runs in passes, and each pass's counts and outcome decide whether another follows (standards README, "When the review stops"). A pass is written down before anything it found is fixed, so that no fix changes what the pass counted. A review may outlast the session that started it, so the session that takes it over needs the passes that ran. While the template was built, a document that recorded its building held them in a table, and that document was deleted once the template was built. No document can take the table's place: a table of passes records what happened, which DOC-01 leaves to the commit messages, the ADRs and the changelog, and it is neither a decision's record nor a release's notes.

Two alternatives were considered:
- The messages of the commits that act on a pass, alone. They already hold each finding, its verification and its resolution. But a pass that finds nothing has no commit, a message is written once the fixes are made, and a review's passes would be gathered from the log, commit by commit.
- The description of a pull request. It suits the review of a change before it merges, and no other: a module that is on `main` has no pull request, and a repository whose developers push to `main` has none at all.

## Decision

A review is recorded in an issue, the home of known work (DOC-07). The review opens it with its scope, and with its areas where it reads the scope in areas. Each pass is written there as it ends, before anything it found is fixed: its number, how many findings each reviewer made and how many both made, how many are `must-fix`, how many of those are regressions, and its outcome. The commits that act on the pass are added once they exist, and their messages hold each finding, its verification and its resolution. The issue closes when the review is complete (standards README, "Passes").

Built code that doesn't follow a rule yet, and a proposal that waits, are issues too, and a review's reviewers are told which open issues cover findings that they don't report again.

## Consequences

- A pass's counts stand as they were written while its fixes are made, and a session that takes a review over reads its passes in one place.
- A review needs the repository's issues: a session that can't write one can't record a pass, and so runs no review.
- A repository made from the template starts with no issues, and so with no review's record, as it starts with none of the template's history.
- No document is written as a review runs, so none has to be kept up with it.

## Status

Accepted.
