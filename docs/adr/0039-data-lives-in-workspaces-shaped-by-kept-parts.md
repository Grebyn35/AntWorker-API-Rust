# ADR-0039: A product's data lives in workspaces, shaped by the parts a fork keeps

## Context

The template serves products of several shapes: teams who share their data, one organization whose users all see the same data, and personal apps, in which nothing is shared. Two questions follow: where a product's data lives in each, and how a fork says which shape it has.

For personal apps, the main alternative was to key a product's data by its user's ID. It lost for three reasons. The checks that keep one tenant's data from another, `check-tenancy` (DATA-16) and the generated test of the permission matrix (TEST-08), read the queries and the routes of data that lives in a workspace. The workspace layer would lie unused. And a fork that later let others share a user's data would migrate every product table.

A workspace that registration creates for each user was considered too, and dropped: it needed a marker on the server, with rules of its own.
It would also have given every invited user a second workspace. <!-- part: invitations -->

The other question had a setting as its alternative, which would leave every fork carrying the code of each shape it doesn't use.

## Decision

- Data that a module adds for its product lives in a workspace, in a table with a `workspace_id`, and account data, such as the profile and the sessions, belongs to the user (DATA-16).
- A product uses workspaces in one of the shapes of architecture.md's "Workspace shapes", and the parts of the template that a fork keeps decide which, never a setting:
  <!-- part: invitations -->
  - Teams: users create as many workspaces as they need, and the people a member invites join one. <!-- part: workspace_creation -->
  - One organization: an operator runs the setup subcommand for each workspace, and the people a member invites join one. <!-- part: workspace_setup -->
  - Provisioned organizations: a superadmin creates each workspace (ADR-0062), and the people a member invites join one. <!-- part: superadmins -->
  <!-- end part: invitations -->
  - Personal: the client creates a workspace whenever a signed-in user belongs to none, and nobody joins one. <!-- part: workspace_creation -->
- A shape is enforced by the routes it removes: a route that a fork keeps treats every caller the same, whatever the fork's client offers.
- A fork chooses its parts once, with `just keep` (ARCH-07). <!-- part: removal -->

## Consequences

- In every shape, the same authorization and the same tenancy checks guard the data (DATA-16, TEST-08), and a fork that comes to share its workspaces migrates none of its product's tables.
- A product whose users share nothing still carries the workspace layer, which its client hides.
- The API has no notion of a personal workspace, and the client keeps each user to one (ADR-0153). <!-- part: workspace_creation -->
- A fork that has chosen its parts carries no code for a shape it doesn't use.

## Status

Accepted.
