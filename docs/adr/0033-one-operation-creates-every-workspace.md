# ADR-0033: One operation creates every workspace, with its owner

## Context

A workspace that its owner's membership doesn't accompany is one that nobody can reach through the workspace's routes, since each authorizes its caller by their membership, and one created without its first audit entry leaves its log without its start. Each part of the template that creates workspaces does so for its own shape, and a fork keeps one or more of them: if each wrote its own rows, what a new workspace holds would differ with the way it was created. The first entry belongs to the new workspace's log, so the creation needs the workspace's ID before it records anything.

The alternative was for each way of creating a workspace to write the workspace and its membership itself, or to add the membership in a step after the workspace commits. Either lets a workspace exist, for a moment or for good, without its owner.

## Decision

- One operation of `workspaces` creates every workspace, inside the unit of work of whatever asks for it: it inserts the workspace's row, adds the owner's membership through `access`, whose access-change signal closes the owner's open streams (ACCESS-006), and records `workspace.created` ([workspaces spec](../spec/workspaces.md#creating-a-workspace)).
- The database gives the workspace its ID (DATA-08), and whatever asks for the creation names the owner, and the scope of the entry as a function of that ID.
- Each part of the template that creates workspaces calls this operation, as the same section of the workspaces spec says.

## Consequences

- The workspace, its owner's membership and its first entry commit together or not at all (ARCH-11).
- A way of creating workspaces that a fork adds needs only to call the same operation, and to say who the owner is and who acts in the entry.
- The owner's open streams close as the membership commits, and their clients reconnect with the new workspace among their memberships (PLATFORM-031).

## Status

Accepted.
