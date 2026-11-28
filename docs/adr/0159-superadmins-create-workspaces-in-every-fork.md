# ADR-0159: Superadmins create workspaces in every fork, and hand them only to members

## Context

A superadmin who creates a workspace becomes its owner, and hands it over through the ordinary ownership transfer (ADR-0066). A transfer swaps the roles of two members, so it hands a workspace only to someone who has joined it. A fork may keep `superadmins` in a shape where nobody joins a workspace, and the question was what the creation of workspaces is there.

One alternative was a creation that exists only where people join workspaces. It would make the part's routes differ between forks, for a route that harms nothing where it gives nobody else a workspace.
In the template's spec, it would exist only where `invitations` does, which a behavior's row can't state, since a row belongs to one part. <!-- part: invitations -->

Two others lost too: a transfer to a user who is no member, which would make them one without their consent, and a creation that names its owner, which ADR-0066 decided against.

## Decision

- A superadmin's creation of a workspace, `POST /v1/superadmin/workspaces`, belongs to the `superadmins` part in every fork that keeps it, and makes the caller the workspace's owner (WORKSPACES-031).
- A superadmin hands over only a workspace that its next owner has joined, through the ordinary transfer (WORKSPACES-015). In a fork where nobody joins a workspace, one that a superadmin creates stays the superadmin's own, as any workspace there stays its creator's (architecture, "Workspace shapes").
- What the part gives such a fork is seeing and deleting workspaces.

## Consequences

- The part's routes are the same in every fork that keeps it.
- No transfer makes a user a member: a workspace's next owner has joined it first.
- In the provisioned shape, a superadmin sets a workspace up and invites its people, its next owner among them, before handing it over. <!-- part: invitations -->

## Status

Accepted.
