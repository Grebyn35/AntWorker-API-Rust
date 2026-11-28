# ADR-0071: The API reference at `/docs`, on the API's own origin

## Context

In development, a page that shows the OpenAPI document and sends its requests lets a developer try each route from a browser. A browser signs in through the session's cookies (AUTH-015), so the page's requests have to carry them, and the page has to show what the running code serves, which `just dev` restarts on every change.

The alternatives were:

- A container beside the API that serves the reference. The document names no server, so such a page sends its requests to its own origin, the container's, and a page on another origin doesn't send the API's cookies without configuration of its own.
- The reference under `/v1`. It would read as part of the versioned contract, though it serves only development and no client is built against it, and a final release fixes the contract under `/v1`.

## Decision

When `ENVIRONMENT` is `development`, the API serves the reference itself, at `/docs`, and the document of the running code at `/docs/openapi.json` (PLATFORM-052). Both are outside `/v1` (API-01) and outside the route builders, so the document leaves them out (API-14). The page sends its requests to the API's own origin, so a sign-in through the page sets the session's cookies, which every later request carries ([platform spec](../spec/platform.md#request-pipeline)). In any other environment, both routes answer 404.

## Consequences

- A developer tries the routes signed in, with no copy of the reference in the repository or the image, and no container to start.
- The page carries a Content Security Policy of its own, which lets it load a third party's script (SEC-12), and no deployment outside development serves that script.
- `.env.example` lists the API's development origins in `CORS_ALLOWED_ORIGINS`, so the page's requests pass the cross-site check (PLATFORM-059).

## Status

Accepted.
