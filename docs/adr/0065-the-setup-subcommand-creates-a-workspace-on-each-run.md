# ADR-0065: The setup subcommand creates a workspace on each run

## Context

In a deployment for one organization, an operator creates each workspace for its owner with the setup subcommand, `setup-workspace`, on the deployment's server. An organization may need more than one workspace, such as one for each of its subsidiaries, so a subcommand that sets up one workspace in all can't serve it. A subcommand that creates a workspace on each run has to keep a run repeated by mistake from creating a second workspace, and has to let one person own several workspaces before they first sign in.

The alternatives were one workspace in all, which leaves such an organization one workspace for every subsidiary, and refusing a run whose name any workspace has, which a rename defeats: once the first workspace is renamed, a repeat of its run would create a second.

## Decision

- Each run creates one workspace for its owner, in one unit of work (WORKSPACES-023), and an operator runs it once for each workspace.
- Each run's name is kept under a unique constraint, so a run with a name that an earlier run was given sets nothing up, whatever the workspace is called by then, and deleting the workspace frees the name (WORKSPACES-027).
- With email on, an account that holds the address owns the workspace when it has proved the address or has no identity, as an account that an earlier run created has until its owner sets a password, so one person may own several workspaces before signing in. When no account holds the address, the run creates it (WORKSPACES-024). With email off, it creates no account (ADR-0150).
- With email on, an account that has an identity and hasn't proved the address is refused, so nobody takes a workspace by registering its owner's address first (WORKSPACES-028).

## Consequences

- An organization's deployment holds as many workspaces as its operator sets up, and one person may own several of them.
- A name is used once while its workspace exists: an operator who means a second workspace gives its run another name.
- The kept names are personal data, as a workspace's name is, so the personal data contract covers them (WORKSPACES-027, DATA-23).
- With email on, an owner who registered their own address before proving it waits for the operator's second run, once they have proved it.

## Status

Accepted.
