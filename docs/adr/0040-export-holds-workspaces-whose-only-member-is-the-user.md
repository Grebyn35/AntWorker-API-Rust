# ADR-0040: An export holds the workspaces whose only member is the user

## Context

The personal data contract (ADR-0031) exports a user's own data and keeps other members' data out, and deleting an account deletes each workspace whose only member is the user, with everything in it (ACCOUNTS-013). A workspace's content belongs to the workspace, not to a member, so an export of the user's own data alone would hold none of it. In a product whose workspaces nobody joins, the export would then leave out everything the user made, while a deletion takes it all.

Two alternatives lost. An export of every workspace the user belongs to would hand them other members' data. An export of no workspace's content would hold little of what a user of such a product made.

## Decision

An export's archive holds the content of each workspace whose only member is the user, the same workspaces that a deletion deletes, and of a workspace that has another member, only the user's membership in it (ACCOUNTS-024). A contract whose module keeps content of workspaces finds those whose only member is the user through `access`, and reads their content by their IDs (accounts spec, "Exporting").

## Consequences

- Export and erasure agree on which workspaces are the user's own: what a deletion would take, an export holds.
- A user of a product whose workspaces nobody joins gets everything they made.
- A workspace's content leaves its user's export once another member joins it.

## Status

Accepted.
