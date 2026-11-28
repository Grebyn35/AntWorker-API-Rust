# ADR-0171: A workspace tells its caller the permissions their role holds

## Context

A client offers in a workspace only what its caller may do there, so it needs to know what their role holds. The plan had a schema endpoint of `system` that listed the permission matrix, from which a client would map the caller's role to what it may do.

That endpoint lost:

- A member holds one role (ADR-0002), so no client picks a member's permissions one by one.
- What a caller may do in a workspace is a fact of their membership, which the workspace already tells by `role`.
- Under roles that a workspace defined itself, which a later release could add, a matrix of the code's roles would tell nothing, while each workspace's own list stays true.
- A route that a final release holds stays (API-18), while one can be added once a client shows that it needs to tell what each role holds.

Other APIs tell the caller in the resource: GitHub gives a repository its caller's `permissions`, Google Drive a file and a shared drive their `capabilities`, Vercel a team its caller's `teamPermissions`, and Sentry an organization its caller's `access`. Google Cloud and Sentry also list their roles with what each holds.

## Decision

- Each workspace that a caller reads, alone or in the list of theirs, carries `permissions`, the names of the permissions that their role holds, as the permission matrix gives them, in its order (WORKSPACES-003, WORKSPACES-007).
- `openapi.json` names the permission that each workspace route takes, as its operation's `x-permission`, and lists the roles from the highest rank to the lowest (ACCESS-001; workspaces spec, "What the caller may do").
- So no client maps a role to what it may do, and no endpoint lists the matrix.

## Consequences

- A client offers an operation where the workspace's `permissions` hold the operation's, and a fork that gives a permission to another role changes no client.
- The permissions tell a client what to offer, and decide nothing: the API refuses what the caller may not do, whatever a client offers (ACCESS-003, ACCESS-004).
- `permissions` holds strings of no set, so a release that adds a permission adds a name within `/v1` (API-18).
- A client that would show what each role holds, such as beside a choice of role, has no route that lists it.

## Status

Accepted.
