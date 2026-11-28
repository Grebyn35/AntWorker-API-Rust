# ADR-0068: The event catalog in an OpenAPI 3.1 document

## Context

A client is built against `openapi.json`, which documents every response of the routes (ADR-0008). The stream of events needs the same: a client has to learn every frame it can send, and the type of each frame's payload, from the document. OpenAPI 3.2 gives the items of a `text/event-stream` a field of their own, `itemSchema`, and OpenAPI 3.1 has no field for the schema of a stream's items.

The alternative was to move the document to OpenAPI 3.2 for `itemSchema`. The generators that most clients are built with, such as openapi-generator and openapi-typescript, don't read a 3.2 document, which would leave those clients no document to be built against.

## Decision

- The document stays at OpenAPI 3.1, and documents every frame the stream sends in its event catalog (REALTIME-008): the component `Frame`, with one schema for each frame type, each in the shape that OpenAPI 3.2 gives an item of a `text/event-stream`, and each payload's type a component of its own.
- The stream's media type names `Frame` in the extension `x-itemSchema` ([realtime spec](../spec/realtime.md#the-event-catalog)).
- The catalog comes from the code: each module declares its events with their payloads' types and registers them with its routes, and `check-openapi` and the test support hold the catalog to the code and the frames to the catalog (API-17, API-19).

## Consequences

- Every generator reads the frames' schemas among the components, so a generated client has a type for each payload.
- A tool that reads only what OpenAPI 3.1 defines doesn't know that `Frame` is the stream's items, which the extension alone says.
- Moving the document to OpenAPI 3.2, once its generators read it, renames one key.
- An event whose payload drifts from its schema fails the test that receives it.

## Status

Accepted.
