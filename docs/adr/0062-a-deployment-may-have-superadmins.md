# ADR-0062: A deployment may have superadmins, who act outside every membership

## Context

A deployment's operator may need to see which workspaces exist, and to delete one, without belonging to it. Some products serve organizations that those who run the deployment set up, where nobody else should create a workspace. Whoever does this needs no membership, so a role, which belongs to a membership, can't express it.

Three alternatives lost:

- Letting such a user past the membership check of a workspace's routes. Every workspace route would then admit a second kind of caller, where each is authorized against the workspace that its path names, by the permission matrix that TEST-08 tests.
- Making a superadmin through a route. A stolen superadmin's session could then make more.
- Showing a superadmin a workspace's content. That would let them read what its members keep there without joining it, as if they were one of them.

## Decision

- A superadmin is a user with a row in `superadmins`, not a role. No route makes one: the subcommand `superadmin` does, which `just` runs on the deployment's server, and, in development, `seed`, through the subcommand's operation. The subcommand ends one, and so does the deletion of their own account (SUPERADMINS-001, SUPERADMINS-003, SUPERADMINS-007).
- A superadmin sees every workspace's name, creation time, member count and owner, and nothing of its content, deletes any workspace, and creates workspaces, which they then own (WORKSPACES-029 to WORKSPACES-031, ADR-0066).
- What authorizes a superadmin's routes is the caller being a superadmin, read inside the request's unit of work, never a membership (SUPERADMINS-004, SEC-08).
- In the provisioned organizations shape, the superadmins are the ones who create workspaces, and the people a member invites join them; a fork chooses that shape by the parts it keeps, never through a setting (ADR-0039). <!-- part: invitations -->
- The `superadmins` module is an optional part (ARCH-07). <!-- part: removal -->

## Consequences

- Only someone who reaches the deployment's server makes a superadmin.
- Every workspace route keeps one way to be authorized, through a membership's role and the permission matrix (SEC-08).
- A superadmin sees a workspace's content only as one of its members.
- Every superadmin must have a second factor (ADR-0063).

## Status

Accepted.
