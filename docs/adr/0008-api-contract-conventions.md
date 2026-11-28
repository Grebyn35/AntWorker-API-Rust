# ADR-0008: API contract conventions

## Context

Clients are built against the API's contract, so every way in which two routes differ for no reason is a case that each client handles. Paths, methods, statuses, error bodies, list shapes and the handling of unknown input each have to be the same on every route, and a fork's new module has to follow them without asking. A contract that only the code holds drifts from what clients were told.

The alternative was to let each module choose its shapes, with an envelope around every body and an error format of the API's own, and to describe them afterwards. An envelope repeats what the status says, and a format of the API's own is one more that each client learns, where RFC 9457's is a standard.

## Decision

- Paths are versioned, plural and lowercase (API-01). Methods carry their HTTP meaning, and an action is a `POST` to a named sub-resource, such as `/transfer` (API-03). The status follows the outcome, such as `201 Created` for a create and `204 No Content` for a delete (API-04).
- A success body is the resource itself, and a list is `items` with an opaque `next_cursor` (API-05, API-06).
- The telemetry proxy's routes answer what the OpenTelemetry Protocol asks of an endpoint (API-05). <!-- part: client_telemetry -->
- An error is an RFC 9457 problem, with a stable `code` and the request's `trace_id` (API-07). Its category alone sets its status (ERR-03), an internal error exposes nothing (ERR-08), and each constraint that a repository relies on maps to a named domain outcome, while one it doesn't map is internal (ERR-05).
- A JSON body's unknown fields and a request's unknown query parameters are refused, and an oversized body gets the 413 problem before it is buffered (API-08, API-09), but on the health probes, which neither check reads (PLATFORM-038).
- `openapi.json` is generated from the code and committed, and a test fails when the document that the binary writes differs from it (API-17). It is the contract clients are built against.
- Events are named `<resource>.<past-tense verb>`, each with a payload type that the event catalog documents (API-19).
- The health probes answer outside `/v1`, and not with a problem, as API-01 and API-07 say, and those rules name their other exceptions.

## Consequences

- A client parses every problem the same way, and acts on its code, never on its text (ERR-09).
- A mistyped field or filter fails loudly, rather than being ignored or returning unfiltered data.
- A change to the contract shows as a change of the committed document, which a pull request's review reads (API-17).
- The checks hold a fork's new module to the same shapes: `check-openapi` reads its paths and its lists, and `check-layers` its request types (API-01, API-06, API-08).

## Status

Accepted.
