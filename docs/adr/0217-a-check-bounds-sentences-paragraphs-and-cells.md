# ADR-0217: A check bounds the documents' sentences, paragraphs and cells

## Context

The documentation rules asked that a document be true, in its home, in its format and with its terms defined, and none said how much a sentence or a paragraph may hold. Neither `check-docs` nor a reviewer, who cites a rule or reports nothing, could name a paragraph that no reader holds in mind, and a count of the documents found sentences of several hundred words, and paragraphs and cells of tables of more than a thousand.

Three alternatives were considered:
- The long rules split into rules with IDs of their own. For the three longest alone, that would have renamed 92 tests and re-pointed 298 citations.
- Rewriting the places that a reader chose. Reviews had named few of them: a count found 50 sentences of more than 100 words that no review had named.
- A test by a reader new to the codebase that every later change would owe, which no check can run.

## Decision

A sentence of a document holds at most 100 words, a paragraph or an item of a list at most 300, and a cell of a table at most 200, and `check-docs` holds the documents that DOC-15 doesn't exempt to it, counting as the doc comment of `crates/xtask/src/words.rs` says.

To fit the bounds:
- A rule's statement that holds more keeps its ID, as paragraphs or as a lead and a list, and its `Check` line may give what each kind of check covers in a list nested under it (DOC-08).
- A behavior whose cell holds more is split into behaviors, and the tests of what moved are renamed for the new behavior (TEST-01).

The operations documents and the guides were each read once by a reader new to the codebase, who did the document's tasks on paper from the document alone, and what stopped a reader was fixed. No rule asks for that reading again.

## Consequences

- Every place over a bound is found and split, the same way in every document that DOC-15 binds and in every fork, and the work ends when the check passes.
- A rule keeps its ID and its citations, however long its statement grows, while a behavior's tests follow the split of its cell.
- A text that would read best whole is split all the same.
- How well a document serves a new reader, beyond its bounds, is left to review and to the reading done once.

## Status

Accepted.
