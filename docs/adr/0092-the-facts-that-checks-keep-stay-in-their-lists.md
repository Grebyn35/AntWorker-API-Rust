# ADR-0092: The facts about the product that checks keep stay in their lists

## Context

A few checks hold facts about the product that no code states in a form they can read: `check-tenancy` which tables hold which kind of data and which jobs select rows across workspaces (DATA-16), `check-layers` which libraries reach other systems (ERR-04), and `check-layout` the files that one module may hold beyond the set every module's take (ARCH-03). A fork edits those lists as its modules grow, so it has to find them.

The alternative was a line in the files that the product already has, such as a comment on a table in its migration. A module that `just new-module` writes needs none of these facts; a migration that a release holds is never edited (DATA-09), so each table that exists would take a migration of its own module just for its fact; and a library or a job has no file of its own to hold its fact.

## Decision

The facts stay in the checks' lists: the tables of each kind and the jobs that span tenants in `check-tenancy`, the libraries that reach other systems in `check-layers`, and the modules' extra entries in `check-layout`. The guide to adding a module names each list and what adds to it ([guide](../guides/adding-a-module.md#what-the-checks-keep-about-the-product)), and a finding of `check-tenancy` on a table that no list holds names the file of its lists.

## Consequences

- A fork finds every such list in one table of the guide. `check-tenancy` and `check-layout` fail until their lists hold what a module added, while `check-layers` checks only the libraries that its lists name, so a library that a fork adds without listing it goes unchecked.
- A module that `just new-module` writes needs no entry in any of the lists.
- A fact sits in the check, away from the code it describes, so a fork that changes the code edits the check's list too.

## Status

Accepted.
