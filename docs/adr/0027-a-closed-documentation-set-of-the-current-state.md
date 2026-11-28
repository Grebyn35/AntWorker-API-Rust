# ADR-0027: A closed documentation set that describes the current state

## Context

Documents and comments that disagree with the code mislead every reader, and each contributor who writes a new kind of document adds another place where a fact may stand, and drift. A fork's developers learn a codebase they didn't write from its documents, and Claude Code reads them as its working rules, so a document that is wrong is followed. History written into a document, such as what changed or what something replaced, goes stale, and leaves the reader to work out what is true now.

The alternative was documentation that grows as it is needed, with notes on what changed. It is easy to write, but one fact lands in several places that drift apart, and nothing checks any of them.

## Decision

- The documents form a closed set, each with one job (DOC-05), in which each kind of fact has one home, and every other mention points to it (DOC-07).
- Documents and comments describe the system as it is, and only this codebase, but for the workspace of the migration that builds the template, which goes once it ends. History lives in commit messages, the architecture decision records (ADRs) and `CHANGELOG.md` (DOC-01, DOC-10, DOC-11, DOC-13).
- A doc comment states its item's contract, an inline comment says only what the code can't show, and no comment argues for the code or holds a to-do marker (DOC-02, DOC-03, DOC-04).
- Documents are written for a developer new to the codebase, keep their formats, bound their sentences, and resolve their links and IDs (DOC-06, DOC-08, DOC-12, DOC-15), and `check-docs` checks what these rules' Check lines give it.
- `CLAUDE.md` holds the working rules for Claude Code. A conformance review runs through the agent and the skill that `.claude/` holds, which follow the procedure of the standards' [Reviews](../standards/README.md#reviews).

## Consequences

- A reader finds a fact in its home, and a change that moves a fact updates what points to it.
- An edit rewrites the text it affects rather than adding a note, so a document reads as one description, and the reasons for a change go in its commit message.
- A new kind of document needs a rule change (DOC-05).
- A fork starts with the documents, the rules and the reviewer, so its own changes have them to follow from its first commit.

## Status

Accepted.
