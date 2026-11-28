# ADR-0156: A superadmin's routes on workspaces belong to `workspaces`

## Context

A superadmin sees and deletes any workspace through routes of their own (ADR-0062), and creates workspaces through another (WORKSPACES-031). Those routes read and change what `workspaces` owns, while who is a superadmin is a fact of its own, with a table, a subcommand and a policy. The question was which module serves the routes.

The alternative was routes of `superadmins` that call `workspaces`. A route over data that a module owns goes in that module, since no other module may query its tables (ARCH-06), and the guide to adding a module says so.
`superadmins` would also have taken `workspaces`' error and the type of a workspace's name from `workspaces`' `mod.rs`, which exports them for `invitations` alone, so each export would exist for either of two parts, which no line of the code can state. <!-- part: invitations -->

## Decision

- A superadmin's routes on workspaces are routes of `workspaces`, in files that the part owns (workspaces spec, "A superadmin's routes").
- `superadmins` holds who is a superadmin: its table, its subcommand, the policy that `platform::authz` asks, and the route that tells a caller whether they are one (SUPERADMINS-006).
- The proof that a caller is a superadmin, `Superadmin`, is a type of `platform::authz`, so `workspaces` and `access` take it without depending on `superadmins`.

## Consequences

- `superadmins` uses `accounts`, `auth` and `audit`, as the dependency graph in architecture §5 shows, and no module depends on it.
- A function that exists only for a superadmin's routes takes the proof, so the compiler keeps any other caller from what only a superadmin may do (superadmins spec, "What authorizes a superadmin's routes").
- `workspaces` holds the handlers, service functions and queries of a superadmin's routes in files that the part owns.

## Status

Accepted.
