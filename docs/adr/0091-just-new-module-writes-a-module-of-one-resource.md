# ADR-0091: `just new-module` writes a module that holds one resource

## Context

A fork adds modules that hold its product's data, and a new module has to follow every rule from its first line: its layout (ARCH-03), its routes' access levels, its migration, its permissions, its spec and the tests that prove it, and its lines in the files that every module shares. Written by hand from the documents, a first route drew each of its requirements from about ten files, and three behaviors changed 29 files.

The alternatives were:

- A module of the layout's files with no resource, which leaves each requirement of a route to be drawn from those files again.
- A template for each kind of module, such as one keyed by a user, before any module asks for one.
- Markers in the shared files where a module adds its lines, a kind of comment that every fork would carry.
- A check that runs the generator on the template's own names, which can't see a form of a name that the replacement misses.

## Decision

- `just new-module <module> [resource]` writes a module that holds one workspace resource, a row with a `name` that the workspace's members create, list, read and rename, and its owner and admins delete, under four permissions, with its migration, spec, tests and the fixtures of TEST-08 (ARCH-03, [guide](../guides/adding-a-module.md)).
- Its templates, in `crates/xtask/templates/new-module/`, are a module's own code and documents under the names `sample_items` and `sample_item`, which it replaces in each form a name takes: in code, in paths, in prose and in IDs.
- It registers the module in the files that every module shares by what each holds there, and where a file doesn't hold its place, as when a fork rewrote it, it writes nothing and names each line to add by hand.
- `check-new-module` writes `order_items`, then `categories`, on a copy of the repository, and runs `just checks` there, on `main`.

## Consequences

- A fork's new module starts from code that already follows the rules, and the guide says how to make it the module the fork needs.
- `just checks` builds no template, so a change of an item that the templates use, such as the signature of a function that another module exports, is proven for them by `check-new-module`, on `main`.
- A module of another kind, such as one keyed by a user, starts from this one and changes what differs.
- A fork whose shared files don't hold the places that the task looks for adds the lines itself, from the list the task gives.

## Status

Accepted.
