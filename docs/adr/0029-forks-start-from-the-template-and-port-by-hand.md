# ADR-0029: Forks start from the template and port its fixes by hand

## Context

The template exists to be forked. Each product starts from it, takes a name of its own, adds its own modules, does without what it doesn't need, and goes on receiving the template's fixes. A product's name scattered over code, images and configuration can't be changed reliably by hand. A feature added without a guide or a scaffold drifts from the rules. A fork that becomes its own product diverges from the template, and can't take the template's history as merges.

Two alternatives were set aside:

- Forks that follow the template by merging its commits: once a fork's code diverges, as a product's does, each merge conflicts where the fork changed the code.
- Cargo feature flags that select modules: a product would carry the code of the features it never uses, and the template would build and test each combination of flags. <!-- part: removal -->

## Decision

- A product starts from the template's files with none of its history, through GitHub's "Use this template" ([Starting a product](../guides/starting-a-product.md)).
- `just rename` gives the fork its own name, in each of the two forms that the files hold it in, and the image takes the name of the repository that publishes it (ARCH-15).
- A guide walks through adding a module, and `just new-module` writes one in the template's layout, with its migration, permissions, spec and tests ([Adding a module](../guides/adding-a-module.md), ARCH-03).
- A fork leaves out the optional parts that it doesn't need, each deleted with everything that exists only for it, through `just keep` or `just remove`, and no Cargo feature flag selects them (ARCH-07). <!-- part: removal -->
- A fork ports the template's changes by hand: each final release's section of `CHANGELOG.md` has upgrade notes that say what to port, and marks its security fixes (DOC-11, SEC-17).

## Consequences

- A fork's history starts at its own first commit, so its releases and its migrations are its own from then on.
- A fork chooses its parts before its first release, since leaving one out deletes the part's migrations, and a migration that a release holds is never deleted (ARCH-07, DATA-09). <!-- part: removal -->
- A fix reaches a fork only as far as its developers port it, and the changelog's notes are what tell them how.
- A fork's modules follow the same rules and checks as the template's, from the layout that `just new-module` writes.
- The product's name stands in the files only in the forms that ARCH-15 gives, so code that shows it reads `PRODUCT`, and code that names the service reads the binary's name.

## Status

Accepted.
