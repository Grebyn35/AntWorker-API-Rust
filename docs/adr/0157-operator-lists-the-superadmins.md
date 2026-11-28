# ADR-0157: An operator lists the deployment's superadmins

## Context

An operator makes an account a superadmin, and ends its being one, through `just` on the deployment's server, never through the API (ADR-0062). Superadmins hold the deployment's widest access, so an operator needs to know who they are. Without a way to list them, the only one would be a query of the database.

The alternative was to leave it to that query. Nothing else asks an operator to query the database, so who holds the deployment's widest access could be checked only by someone who writes SQL.

## Decision

An operator sees who the deployment's superadmins are through `just` on the server, as they make one and end one: the subcommand `superadmin list` lists them (SUPERADMINS-008), which `just superadmin` runs on the server (deploy, "Superadmins"). It changes nothing and records nothing. ADR-0158 says how the list shows each superadmin.

## Consequences

- Who the superadmins are is checked with the same task that changes it, by someone who reaches the server.
- The subcommand prints who the superadmins are, which ADR-0158 keeps from the logs.

## Status

Accepted.
