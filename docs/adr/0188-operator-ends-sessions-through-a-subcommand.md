# ADR-0188: The operator ends sessions through a subcommand on the server

## Context

Requirement 7.4.5 of the Application Security Verification Standard (ASVS) asks that an application's administrators can end the sessions of one user, or of every user: of one account whose tokens may have reached someone else, and of every account when every session's may have, such as after a fault that wrote tokens where they don't belong.

The alternatives were:

- a route of an administrator's, which would need a role that spans every account, and the API's core has none;
- for every account, one transaction, which would hold every user's row for its whole length, and take the sessions of many users in an order that their own requests don't share.

## Decision

An operator ends the sessions of one account, or of every account, through the subcommand `end-sessions` on the deployment's server, which `just end-sessions` runs (AUTH-094). No route does it, as no route removes a lost second factor. It ends an account's sessions as the account's own request ends them, the user's row first. For every account, it ends each user's sessions in a unit of work of their own (ARCH-11).

## Consequences

- Ending another user's sessions takes the access to the server that the operator's other subcommands take, and no role of the API's.
- An end of every account's sessions holds one user's row at a time, and takes it as the user's own requests do, the row before the sessions.
- A run that stops partway has ended the sessions of the accounts it came to, and a second run ends the rest; a session that starts while it runs, once its account's turn has passed, stays.

## Status

Accepted.
