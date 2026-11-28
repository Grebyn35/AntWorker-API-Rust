# ADR-0158: The list of superadmins prints their addresses to the operator alone

## Context

An operator lists the deployment's superadmins through the subcommand `superadmin list` (ADR-0157). An operator names an account by its email address, as the subcommand's `add` and `remove` take it, but an address is personal data, which no log, span or metric label may hold (OBS-04). Where the list is written so decides what it may show.

Two alternatives lost:

- A list of user IDs in the subcommand's log. An operator could match an ID to a person only through a query of the database, the query that ADR-0157 spares them.
- The addresses in the log, which the telemetry would keep.

## Decision

The list shows each superadmin's email address, with the user's ID, which the logs and the audit entries name them by, and when they became one (SUPERADMINS-008). The subcommand prints the lines to its standard output, for the operator who ran it, outside the logging setup, and its log says only how many it listed (superadmins spec, "The subcommand").

## Consequences

- An operator reads who each superadmin is without a query of the database, and can match a user ID in the logs to a person.
- The addresses reach the operator's terminal alone: no log line and no telemetry holds them, and the one-off container that ran the subcommand goes when it ends, with what Docker kept of its output.

## Status

Accepted.
