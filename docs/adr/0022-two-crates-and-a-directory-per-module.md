# ADR-0022: Two crates, and one directory per feature module

## Context

The API is forked and extended by developers who add features of their own, so its code must make a feature easy to find, add and change, and keep shared mechanisms apart from product rules. Code laid out by layer, with a directory each for handlers, services, repositories and models, spreads one feature over all of them. Traits written only so that services can be mocked add a second copy of every interface. A mechanism that learns about a feature can't serve the next one, and a module that queries another's tables can't change its schema alone.

Two alternatives were set aside:

- One crate per module: Cargo would isolate every module, but each feature that a fork adds would need a crate of its own, with its manifest and its wiring.
- The layout by layer: it keeps each layer's code together, but adding a feature touches every one of its directories.

## Decision

- The API is two crates: `platform`, the shared mechanisms, which holds no product rules, and `app`, the feature modules, their routes and the composition root. Cargo keeps `platform` from depending on `app`, and a third crate, `xtask`, holds the custom checks and tasks, on which neither depends (ARCH-01, ARCH-02).
- Each feature module is one directory with fixed file names (ARCH-03), used only through its `mod.rs` (ARCH-04), along an acyclic graph of dependencies (ARCH-05), and reading and writing only the tables it owns (ARCH-06).
- Inside a module, a handler extracts its inputs, receives its authorization through its types, calls one service function and shapes the response (ARCH-08), a service holds the rules and no HTTP types (ARCH-09), and a repository holds only SQL (ARCH-10). An operation passes one unit of work through every module it calls (ARCH-11), which its service opens, or the proof that authorizes its route (ARCH-08), and which its service commits (architecture §5).
- One composition root builds every service (ARCH-12). A trait abstracts a dependency only to invert one that the graph forbids, or to cover an external system with more than one implementation, and never so that something can be mocked (ARCH-13).
- A task that runs the application's logic against the database, such as `migrate` or `seed`, is a subcommand of the binary, and a script reaches the database only through Postgres's own tools (ARCH-14).

## Consequences

- A module's Rust code lives in its directory, which `just new-module` writes in this layout (ARCH-03).
- The compiler holds the crate boundary and a module's privacy, and `check-deps`, `check-table-ownership` and `check-layers` hold the graph, the tables and the layers, with review for the rest (ARCH-04 to ARCH-06, ARCH-08).
- A module that needs another's data calls that module's batch read rather than joining its tables (ARCH-06), which can cost a query that a join would save.
- With no mocks of the code's own, tests run against the real database (ADR-0023).
- Modules are isolated by visibility and checks within one crate, not by Cargo, so the checks carry what separate crates would have enforced.

## Status

Accepted.
