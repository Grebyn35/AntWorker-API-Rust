# ADR-0152: The seed creates a workspace in each way the fork's parts do

## Context

The `seed` subcommand fills a development database through the API's routes, as a client does, so a developer has accounts and workspaces to sign in to (SYSTEM-003). Every product's data lives in a workspace, so a seed that created none would leave accounts that can do nothing. In a fork where an operator sets each workspace up with `setup-workspace`, a route may create none at all.

One alternative was a seed that creates workspaces through a route alone. A fork in which no route creates one would get accounts that can do nothing, since no client of it creates a workspace.
Its invitations would also exist only where two parts are kept together, which no row of the spec's behaviors can state, since a row belongs to one part. <!-- part: invitations -->

The other was a seed that inserts the workspace with a query of its own. The seed runs no query of its own, so it holds no knowledge of a module's tables that a change to them could leave behind.

## Decision

- Each part that creates workspaces adds its own step to the seed, in the way that a deployment of the fork creates them, and the first workspace that the seed creates is Olivia's: what a later step does in a workspace, it does there.
- This part's step sets the workspace Acme Labs up for Olivia, as an operator's run of `setup-workspace` does, through the operation that the subcommand runs, which the composition root hands the seed, since `system` uses no other module (SYSTEM-009).
- The route's step has Olivia and Mia create their workspaces through `POST /v1/workspaces`, before any other (SYSTEM-008). <!-- part: workspace_creation -->

## Consequences

- A fork in which an operator sets up every workspace still gets one in its development database to sign in to.
- A step that works in a workspace works in the first one that the seed created, whichever part created it, so each step of the seed belongs to one part alone.
- The seed invites its accounts to the first workspace it created, Olivia's (SYSTEM-005). <!-- part: invitations -->
- Beside its routes, the seed calls the setup's operation, which the composition root hands it, and still runs no query of its own.

## Status

Accepted.
