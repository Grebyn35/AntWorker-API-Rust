# ADR-0165: A member acts only on an invitation at a role below their own

## Context

A member can change or remove only members at roles below their own, and can assign only roles below their own (SEC-09, ADR-0002). An invitation offers a role, and the question was whether that rank governs what a member does with an existing invitation: refreshing it, changing it, sending it again and cancelling it. A second question was who reads a workspace's invitations, with their addresses.

The alternatives:

- One permission to act on every invitation, whatever role it offers. An admin could then renew or withdraw the owner's offer of the admin role, which the admin couldn't make.
- Reading the invitations for admins alone. It would keep from the members the pending invitations and their addresses, while every member reads the members' addresses (`members.read`).

## Decision

- An invitation offers its role, so SEC-09's rank governs it: a member invites, refreshes, changes, sends again and cancels only an invitation at a role below their own, and changes it only to a role below their own (SEC-09, INVITATIONS-014).
- `access::offerable` decides which roles those are, so `access` decides the rank of an invitation, as it decides a member's (SEC-08).
- `invitations.read`, reading a workspace's invitations with their addresses and receiving their events, is every role's; `invitations.create`, which covers sending again, `invitations.update` and `invitations.cancel` are the owner's and the admins' (access spec, "Roles and permissions").

## Consequences

- No member renews, changes or withdraws an offer of a role that they couldn't offer themselves.
- An admin acts on the invitations at the member role, and the owner on every invitation.
- Every member sees who is invited, with their addresses, as they see the members.
- Each route that acts on an invitation has tests that act on one at an equal rank, and at a higher rank wherever one can exist, as SEC-09's Check asks.

## Status

Accepted.
