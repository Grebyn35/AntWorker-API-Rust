# ADR-0170: The action catalog is given in the document alone

## Context

Each audit entry holds an action, which a module declares in its `audit.rs`, with its description, the logs that record it, its kinds of resource and the type of its details. A client labels the actions that it shows and offers a log's filters, and a client generated from `openapi.json` needs a type for each action's entries. ADR-0169 gave the catalog both in the document and at run time, through `GET /v1/audit-catalog`. The question was whether the route serves a client that the document doesn't.

The route lost. It served a client that has no document to be built from, and that shows the API's labels. A client of this API holds its own labels, in its users' language, as it acts on an error's code rather than its text (ERR-09), and an action's name reads as `<resource>.<past-tense verb>` where a client holds no label for it. A route that a final release holds stays (API-18), while one can be added once a client shows that it needs it. GitHub, Okta and Stripe publish the actions of their logs, or their events, as documentation; Slack's audit API lists its actions at run time, and has no such document.

## Decision

- The action catalog is in `openapi.json` alone, as the event catalog is (ADR-0068): the component `AuditEntry`, a `oneOf` with one schema for each action, in the order of their names (AUDIT-012), each the schema of an entry of that action, from its declaration in its module's `audit.rs` (AUDIT-014).
- No route lists the actions at run time: the fork's code alone decides them, so a client learns them from the document that it is built against, as it learns the routes, the error codes and the events (audit spec, "The action catalog").
- The capabilities list no audit action: they list the features that a deployment can turn off, and the parts of the template that change what a client offers (ADR-0009, ADR-0118).

## Consequences

- A generated client has a type for each action's entries, with their details, and one type that names every action.
- A list's items stay `LoggedEntry`, whose `action` is a string of no set, so a client reads an entry of an action that its document lacks, such as one that a later release adds.
- A client learns of an action that a fork adds only from the fork's document.
- The API serves one route fewer that a final release would have to keep.

## Status

Accepted.
