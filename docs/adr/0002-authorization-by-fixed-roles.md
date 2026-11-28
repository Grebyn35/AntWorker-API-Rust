# ADR-0002: Authorization by fixed roles and one permission matrix

## Context

Every workspace action needs one answer to who may take it: changing the workspace, acting on another member, reading the audit log, receiving the workspace's events. When each handler checks for itself, one forgets, and two checks of the same permission drift apart. When each membership holds its own copy of its permissions, adding a permission leaves every existing member without it, and two members of one role can hold different sets.

Custom roles, which a workspace's owner defines and gives the permissions they choose, were considered and not built. They suit a product whose customers shape their own teams, but they need a table of roles and their permissions, a policy that reads it, routes that manage it, a rank for each role so that the rules of who may change whom still hold, and tests of every route against roles that exist only at runtime. A template that fixes its roles in code holds none of that, and leaves it to a fork that needs it.

## Decision

- Each membership holds exactly one role, `owner`, `admin` or `member`, and each workspace has exactly one owner (ACCESS-001). The roles and the permission matrix are defined in code, in `access`, and a role grants exactly the permissions the matrix gives it (ACCESS-002).
- Every workspace route declares in its type the permission it requires, and the policy of `access` makes every permission decision, inside the request's unit of work (API-14, SEC-08, PLATFORM-009).
- Role rank limits who may change whom, and a transfer, leaving and a workspace's deletion are the exceptions that SEC-09 states: a transfer swaps the owner's role and an admin's.
- The audit log has permissions of its own, `audit.read` and `audit.read_clients`, the second for its entries' IP addresses and user agents (SEC-18, AUDIT-010). A workspace's event reaches a member only when their role holds the event's permission (SEC-19), and a reader of the workspace's log sees, beside the entries that need no permission, those whose permission their role holds (AUDIT-007).
- A generated test runs every workspace route against every role and a non-member (TEST-08).
- Custom per-workspace roles are not built: no workspace defines a role or changes what one grants.

## Consequences

- Adding a permission is one type and one row of the matrix, and every member of a role holds it at once.
- No handler checks a role, so one place decides, and a change to the matrix or to a route's permission is proven on every workspace route by TEST-08.
- A role is a value of a closed set: the schema holds it as the type `workspace_role`, and API-18 lets a new role into the contract only with a `/v2`. A workspace tells its caller the permissions their role holds (WORKSPACES-007), so a client can decide what to offer by permissions, without holding the matrix.
- A product that needs custom roles replaces the matrix that `access` reads with roles it stores, and decides what rank such a role has. The routes declare permissions, not roles, so their declarations stay as they are.

## Status

Accepted.
