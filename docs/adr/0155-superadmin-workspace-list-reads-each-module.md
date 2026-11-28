# ADR-0155: A superadmin's list of workspaces reads each module in turn

## Context

A superadmin sees every workspace's name, creation time, member count and owner (ADR-0062). The name and the creation time are `workspaces`' columns, the owner and the member count come from the memberships, which `access` owns, and the owner's name and address belong to `accounts`. A module reads another's data only through that module's functions (ARCH-06), so no one query joins them.

Two alternatives lost:

- Views that each module would offer the others to join. They would put every user's name and address one join from any module's query, where `accounts::profiles` gives only the users asked for, and would be a second way to read a module's data, for a page that three steps read through indexes.
- A search by the owner's name or address, which ADR-0062 doesn't ask for. It would hand `accounts` the ID of every workspace's owner, which a deployment's workspaces outgrow.

## Decision

The list is ordered by creation and searched by the workspace's name, the columns that `workspaces` owns, and each page is read in three steps, the second and the third by the IDs that the step before gave (workspaces spec, "A superadmin's routes"):

1. A page of the workspaces, the latest created first, kept to those whose name contains the search.
2. Each one's owner and member count, from `access::census`.
3. The owners' names and addresses, from `accounts::profiles`.

ARCH-06 stands as it is: a module reads another's data through that module's functions, never through a view of its tables.

## Consequences

- No query of the list reaches another module's tables, and `access::census` and `accounts::profiles` each read for the IDs that they are given.
- A workspace that a deletion takes between the first step and the second drops out of the page.
- A list that must be ordered by a column of another module, such as members by name, can't be read in one query: the module that owns the column would have to page it.

## Status

Accepted.
