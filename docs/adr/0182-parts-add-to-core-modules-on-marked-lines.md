# ADR-0182: Parts add to core modules on marked lines, with no registration points

## Context

An optional part adds what it needs to the core modules: its registration in the composition root, its members of the capabilities, its steps in `seed`, its permissions in the role matrix, and behavior inside a core module's own operations. Each such line carries the part's marker, so that a removal deletes it. The question was whether the core modules should offer registration points instead, such as a trait and a list for each kind of addition, so that a part marks fewer lines in their files.

A count of the lines that the parts marked in the Rust files that no part owns whole found that the four kinds that recur across parts, which a registration point could hold, were about a seventh of them, and a registration point keeps a line for each thing it registers. The other six sevenths were behavior inside core modules, which no registration point holds.

Against that saving stood two costs. A trait and a list for each kind would stay in every fork for good, where a fork removes its parts once, before its first release. And the compiler checks a part's variant of an enum and its arm of a `match` in every removal that `check-removable` builds, where an entry of a list is checked by nothing but a test.

## Decision

A part adds what it needs to a core module in files that it owns whole and on marked lines of the module's other files, and no core module offers a registration point so that a part marks fewer of its lines (ARCH-07, ARCH-03). A list that the core holds for its own sake takes a part's entry on marked lines too, as the registry of the OAuth providers in `auth/providers/` does.

## Consequences

- A part's additions to the core are spread over the core's files, on marked lines, which `check-parts` reads in each removal and `check-removable` builds.
- A fork that has chosen its parts carries no trait or list that exists only to make parts removable, and `just keep` takes the markers out of what it keeps (ADR-0209).
- Adding a part means marking each line it adds to a core file, rather than implementing a trait once.

## Status

Accepted.
