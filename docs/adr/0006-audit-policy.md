# ADR-0006: Audit policy

## Context

An audit log answers who did what, to whom, and when, for a workspace's owner looking into a change, for a user who wants to see what was done to them, and for an operator after an incident. It answers only if it holds every change, agrees with what committed, and names the target of an action in a column that a read can filter by. It is also kept longer than most data and read by more people, so what it holds of a person matters more than anywhere else.

The alternatives were to audit the actions that each module chose, which leaves gaps that nobody sees, to write entries outside the change's transaction, which ADR-0001 rules out, and, on an account's deletion, to keep the user's identity in other logs until retention removed it.

## Decision

- What is audited is what DATA-22 lists: every change that a request, an enqueued job or an operator's subcommand makes to data a module owns, each security failure it names, such as a failed sign-in to an account that holds its email, a wrong current password, a reused refresh token and a refused authorization, and each read that a module's spec names. Platform bookkeeping and scheduled maintenance aren't audited, and metrics count them instead.
- An entry commits or rolls back with the change it records (AUDIT-001), and its actor and its scope, which names its log, come from the proof the unit of work acts under, never from the caller's input (AUDIT-002).
- An entry belongs to one log, a workspace's or a user's own. Its target is a column of its own, and a user reads every entry whose target they are (AUDIT-008).
- The values that a module records in an entry are IDs and non-personal fields, with an email only as a keyed hash, and an entry records the IP address and user agent of its request, which a workspace's log shows only to a reader whose role holds `audit.read_clients`, and a user's own read only of the entries that were theirs (SEC-18, AUDIT-003, AUDIT-010).
- An entry is kept for `AUDIT_RETENTION_DAYS`, from 90 to 3,650 days (AUDIT-011), and the database keeps `app` from deleting one recorded in the last 90 days but through the foreign keys of a user's or a workspace's deletion (AUDIT-005).
- Deleting a user deletes their own log, and removes their ID from every other log, with the IP address and user agent of each entry they acted in (AUDIT-006).

## Consequences

- The log agrees with what committed, at the cost of a write in each change's transaction.
- An entry's email can be matched against an address only with the key of its hash.
- After a user's deletion, a workspace's log still shows what was done, by an actor that it leaves unnamed.
- A compromised API process can delete an entry of the last 90 days only through a user's or a workspace's deletion, and, beside those, any older entry that the retention still keeps (AUDIT-005).

## Status

Accepted.
