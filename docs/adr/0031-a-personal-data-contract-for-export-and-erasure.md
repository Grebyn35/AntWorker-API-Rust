# ADR-0031: A personal data contract for export and erasure

## Context

The General Data Protection Regulation (GDPR) gives a user the right to a copy of their data, in a machine-readable format (Articles 15 and 20), and the API deletes an account with its data. That data lives in the tables of many modules, and a fork adds more. An export or a deletion that one module carries out by reading every other module's tables would break the modules' boundaries (ARCH-06), and would miss each table added after it was written.

Two alternatives were set aside:

- Code of its own for the export and for the deletion: the two would drift apart, so a table could be deleted and not exported, or the reverse.
- An export that holds no workspace's content: a user whose workspaces have no other member would get none of what they made there, though a deletion deletes those workspaces with the account.

## Decision

- Every module that stores personal data implements one contract, `PersonalData`, which names the module's columns that reference a user or hold personal data, adds what the module keeps of a user to their export, and erases it in their account's deletion. The composition root registers each contract (architecture §5).
- A test fails on a column that references a user, or that its migration comments as personal data, while no registered contract covers it (DATA-23).
- Deleting an account runs every contract's erasure in one unit of work, once the precondition of ACCOUNTS-012 holds: the user owns no workspace that has another member (ACCOUNTS-013).
- An export is asynchronous: a request that a recent proof of the user allows, one in 24 hours at most, enqueues a job that builds one archive from every contract, which the user downloads until it expires (ACCOUNTS-020 to ACCOUNTS-027).
- An export holds the user's own data, and the content of each workspace whose only member is the user, the workspaces that a deletion deletes (ACCOUNTS-024).

## Consequences

- A module's export and its erasure stand side by side in its contract, and `accounts` runs both without depending on every module.
- A fork's new column that references a user fails the test until a contract covers it.
- A ready archive keeps a copy of the user's data until it expires, 7 days after it became ready (ACCOUNTS-022).
- What a user made in a workspace shared with others stays the workspace's: their export leaves it out, and their deletion leaves it to the workspace (ACCOUNTS-014, ACCOUNTS-024).

## Status

Accepted.
