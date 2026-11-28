# ADR-0069: Seed creates its data through the API's routes

## Context

`seed` fills a development database with accounts and workspaces, so that a developer can sign in and use the API at once. Its data has to look like a client's: rows that pass the checks a request passes, with the audit entries and the events that the request records, and it has to keep doing so as the modules' tables change.

The alternatives were:

- Calling the services. Their operations take proofs that only a request's authentication and authorization build, such as `Principal` and `Authorized<P>`, so a seed that called them would need entry points of its own.
- Writing rows of its own. They would bypass the domain types, the audit entries and the events, and would drift with every change of the schema.

## Decision

`seed` sends the API's own routes, in process, the requests that a client that sets its own headers would, and reads the answers (SYSTEM-003, [system spec](../spec/system.md#seed)). Each request passes the same pipeline as any other, so its operation opens its unit of work as a request's does, as the role `app` (DATA-12), and the seed runs no query of its own.
A workspace that an operator sets up has no route, so the seed plays the operator for that step, through the operation that the subcommand runs (ADR-0152). <!-- part: workspace_setup -->
An operator makes a user a superadmin, so the seed plays the operator for that step too, and the superadmin's client for the rest (ADR-0160). <!-- part: superadmins -->

## Consequences

- Every row that the seed's requests make has passed a client's checks, and the seed holds no knowledge of a module's tables that a change to them could leave behind.
- The seed's steps are requests, but for what only an operator does, so they change with the routes they send, as a client's requests do.
- With email on, the seed runs, beside its requests, the jobs that its registrations enqueued, and reads the emails they send to an inbox of its own, as a client would through the deployment's jobs and its mailbox.

## Status

Accepted.
