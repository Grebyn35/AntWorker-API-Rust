# ADR-0263: An accepted record is exempt from the other rules of documents by its status

## Context

An architecture decision record (ADR) records what held when it was accepted. The rules of documents may change after that: a rule that it cites is retired, a heading that it links to moves, a bound on a sentence's words narrows. A record that had to keep up would be rewritten, and stop being a record, so an accepted ADR is bound by none of them, while its own text is kept as it is (DOC-10). The checks have to tell which ADRs are accepted, in the template and in every repository made from it.

A repository made with GitHub's "Use this template" holds the template's files and none of its history, and so none of its tags, and the copies that the checks make of the repository hold none either (ARCH-03, ARCH-15). The alternatives were:

- An ADR exempt once the newest final release holds it, as the release's tag shows. A repository made from the template would then hold every ADR to every rule, and fail its first checks on one that cites a rule the template retired since.
- The copies reading the release of the repository they copy. They would then pass where a repository made from the template fails, and no longer check what a fork receives.
- ADRs that cite nothing that may go, no rule, behavior or link. They would lose what ties each decision to the rules that carry it.

## Decision

- An ADR's status is in its file: `Proposed.` while its text is reviewed, `Accepted.` once its review ends, or `Superseded by` and a later ADR (DOC-10).
- An accepted or superseded ADR is exempt from the other rules of documents, which `check-docs` applies to every proposed one as to any document. The catalog still reads an exempt ADR's first line for its ID, and a link of another document into one still resolves against its headings.
- The text of an ADR that the newest final release holds is compared with the release's, where the repository holds the release's tag: it keeps its text, its path and its status, but for a change from `Accepted.` to superseded.

## Consequences

- The template, a repository made from it, and each copy that a check makes read the same ADRs as exempt, from the files alone.
- An ADR is written as proposed, checked as any document is while it is reviewed, and accepted by its status's change once its review ends.
- Nothing checks that an accepted ADR keeps its text until a final release holds it: review checks it until then, and the release's tag from then on.

## Status

Accepted.
