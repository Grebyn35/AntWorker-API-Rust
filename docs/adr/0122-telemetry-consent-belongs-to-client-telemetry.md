# ADR-0122: Telemetry consent belongs to `client_telemetry`

## Context

A user chooses whether their clients send their telemetry, and the server enforces the choice where the telemetry arrives (ADR-0007). One module stores the choice. `accounts` holds the user's record, so a table of the user's preferences in `accounts` could have held it, or the module that enforces the consent could.

A table of preferences would have held the consent alone: the other preference a user could have, a default workspace, has no place, since the server keeps no active or default workspace (ADR-0003). And a fork without client telemetry would keep, in a module that every fork keeps, a consent that nothing reads.

## Decision

`client_telemetry` owns each user's consent, in a table of its own, `telemetry_consents`, and enforces it on the server: no batch of a caller whose consent isn't `true` reaches the collector (CLIENT_TELEMETRY-005). A user reads and chooses their consent through the part's own routes (CLIENT_TELEMETRY-001, CLIENT_TELEMETRY-002), and the part's personal data contract exports it and erases it with the account (CLIENT_TELEMETRY-003). `accounts` keeps no preferences.

## Consequences

- The consent goes with the part, so a fork without client telemetry keeps no table and no route for it.
- `accounts` and `auth` don't know the part, so neither the user's record nor a session's answer holds the consent: a client reads it from the part's route once its user has signed in.
- A user who never chose has no row, and reads `false`, so no row has to be created for every user at registration.

## Status

Accepted.
