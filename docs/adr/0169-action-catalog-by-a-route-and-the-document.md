# ADR-0169: The action catalog is given by a route and in the document

## Context

Each audit entry holds an action, which a module declares in its `audit.rs`, with its description, the logs that record it, its kinds of resource and the type of its details. A client offers a log's filters and labels the actions that it shows, and a client generated from `openapi.json` needs a type for each action's details. The question was where a client learns the actions: at run time, from the document, or both.

The alternatives:

- The document alone, as ADR-0068 gives the event catalog. It leaves a client no list at run time for a log's filters, and a client built against the template could label none of a fork's actions.
- A route alone. It gives a generated client no type for an action's details, and `check-openapi` no committed list to read.
- `/v1/audit-actions`, a collection, which API-06 would page, rather than one resource that holds the actions.
- The route in `system`, as the plan had it, which would give `system` an edge to `audit`, whose types the catalog holds.

## Decision

The action catalog comes from each action's declaration in its module's `audit.rs`, with its description, its logs, its kinds of resource and the type of its details, and is given both ways:

- At run time, by `GET /v1/audit-catalog`, which `audit` serves, public, as the capabilities are: it holds what the fork's code declares, and nothing of a user or a workspace. So a client offers a log's filters, and labels a fork's actions, without being built against the fork.
- In `openapi.json`, by a component for each action, so a generated client has a type for each action's details, which the compiler holds each entry to.

## Consequences

- The route and the document come from one declaration, so they list the same actions.
- `system` gains no edge to `audit`, and the route is a part of the API that a final release would then keep (API-18).
- A fork's actions reach a client that was built against the template, through the route.

## Status

Superseded by ADR-0170.
