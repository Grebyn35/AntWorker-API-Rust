# ADR-0124: Erasing a user anonymizes audit entries through foreign keys alone

## Context

Erasing a user (ADR-0031) anonymizes the entries of other logs that name them: a workspace's log keeps what they did there, but not who they were, nor the IP address and the user agent of the entries they acted in. The audit log is also one that the API's database role, `app`, may only add to and read, but for what a user's or a workspace's deletion changes or deletes, and, of the entries recorded more than 90 days ago, what the retention deletes, so that a compromised API process can't rewrite who did what (AUDIT-005).

The alternative was to grant `app` `UPDATE` on the columns of an entry that name a user and hold its client. With it, a compromised API process could erase who did what in every log, without deleting any account.

## Decision

The schema carries out the anonymization (AUDIT-006):

- An entry's actor and target reference `users` with `ON DELETE SET NULL`, as DATA-05 allows a reference to a user from a row that outlives them.
- An entry's client IP and user agent live in a table of their own, `audit_entry_clients`, whose row references the entry, and the user whose client it was, each with `ON DELETE CASCADE`, so it goes with the entry or with that user's account, whichever goes first.
- Postgres carries out a foreign key's action with the privileges of the table's owner, so a user's deletion, which `app` may make, anonymizes the entries while `app` holds only `INSERT` and `SELECT` on both tables (AUDIT-005).

## Consequences

- A compromised API process anonymizes an entry only by deleting the account that the entry names.
- A foreign key's action sets to null only its own columns, which is why an entry's client lives in a second table: recording an entry writes the entry and its client in one statement.
- The user's own log goes with their account, and the entries of every other log stay, without their ID, their IP address and their user agent.

## Status

Accepted.
