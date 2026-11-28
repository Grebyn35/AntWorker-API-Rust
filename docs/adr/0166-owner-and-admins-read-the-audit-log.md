# ADR-0166: A workspace's owner and admins read its audit log and its clients

## Context

A workspace's audit log records who did what in it, and an entry keeps the IP address and the user agent of the request that recorded it (AUDIT-010). Those are personal data, which a workspace's log shows only to a reader who holds a permission of their own for them (SEC-18). The question was which roles read a workspace's log, and which of them see its entries' IP addresses and user agents.

Three alternatives lost:

- Every member reading the log, with every member's IP address and user agent.
- The log for every member, without the IP addresses.
- The IP addresses for the owner alone, since a member sees their own in their own log, and no route acts on an IP address. A workspace whose owner is seldom there would then keep nobody who investigates with them.

## Decision

- `audit.read`, reading a workspace's log, and `audit.read_clients`, reading the IP address and user agent of each of its entries, are the owner's and the admins' (access spec, "Roles and permissions"; AUDIT-007, AUDIT-010).
- A user reads their own log, with the IP address and user agent of each entry that was theirs, and every entry of a workspace's log whose target they are, whether or not they are still a member of the workspace (AUDIT-008, AUDIT-010).

## Consequences

- A user at the `member` role reads none of a workspace's log but the entries whose target they are, and no other member's IP address or user agent.
- An owner who is seldom there has admins who investigate with them, with what each entry's client shows.
- The log and its clients take separate permissions, so a role can hold the first without the second.

## Status

Accepted.
