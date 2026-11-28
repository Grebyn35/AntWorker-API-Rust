# ADR-0066: A superadmin owns the workspaces they create

## Context

Where superadmins create workspaces for the organizations a deployment serves, a superadmin sets each workspace up and hands it over when asked. Someone has to own the workspace from the moment it exists, since each workspace has exactly one owner (ACCESS-001). A superadmin otherwise sees only what ADR-0062 gives them of a workspace, its name, creation time, member count and owner, and never its content.

One alternative was a creation that names another owner, who joins at once, which needs a way of creating a workspace that no other creation has.
Naming an owner who joins through an invitation was another, which leaves the workspace without an owner until the invitation is accepted. <!-- part: invitations -->

## Decision

- A superadmin who creates a workspace becomes its owner, as whoever creates a workspace through a request does: their route calls the one operation that creates every workspace (WORKSPACES-031).
- They hand it over as any owner does, through the ordinary transfer to an admin of it, and may then leave it (WORKSPACES-015, WORKSPACES-014). A transfer swaps the roles of two members, so only a workspace that its next owner has joined is handed over (ADR-0159).
- They see its content through their membership, as a member, and never as a superadmin.

## Consequences

- No special handling: a superadmin's workspace has one owner from its creation on, and its handover is the transfer that every owner uses.
- What a superadmin sees as a superadmin stays ADR-0062's metadata of every workspace they don't belong to, while a workspace they own shows them its content as it shows any owner.
- A workspace that nobody else joins stays the superadmin's own.

## Status

Accepted.
