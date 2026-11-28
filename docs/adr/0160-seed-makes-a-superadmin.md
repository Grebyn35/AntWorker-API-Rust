# ADR-0160: The seed makes a superadmin, who creates a workspace

## Context

Each part that creates workspaces adds its own step to the `seed` subcommand, so a developer of any fork gets a workspace to sign in to. In a fork whose only creation of workspaces is a superadmin's, the seed would create no workspace without a superadmin, and no route makes a superadmin: an operator does, through the subcommand `superadmin`. A superadmin's routes serve only an account with an authenticator app (ADR-0154).

The alternatives:

- A seed without a superadmin, which would create no workspace in such a fork.
- Olivia as the superadmin. Every sign-in as the account that a developer uses most would then take an app's code, in every fork that keeps the part.
- A superadmin without an app, whom no route of a superadmin's serves.
- A code for the app computed from the setup's expiry, which would tie the seed to the 15 minutes that a setup lasts (AUTH-055).

## Decision

- The seed registers Sam Superadmin and makes the account a superadmin through the operation that the operator's `superadmin add` runs, which the composition root hands it, since `system` uses no other module (SYSTEM-010).
- Sam then sets an authenticator app up through the routes that a client uses, and creates the workspace Acme Holdings through `POST /v1/superadmin/workspaces`. The seed prints the app's secret beside the accounts.
- The seed reads no clock (CODE-06), so it computes the code that confirms the app from the time that a re-authentication answers, by the database's clock (system spec, "Seed").
- Sam invites Olivia to Acme Holdings as an admin, transfers it to her once she accepts, and leaves it, so the first workspace of a fork of the provisioned shape is hers too. <!-- part: invitations -->

## Consequences

- A fork whose only creation of workspaces is a superadmin's has a workspace in its development database.
- A developer signs in as Sam with a code of an authenticator app that holds the printed secret.
- For Sam, the seed acts as the operator for one step, and as the superadmin's client for the rest.

## Status

Accepted.
