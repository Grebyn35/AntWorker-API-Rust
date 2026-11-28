# ADR-0234: A preflight allows the headers that the routes read

## Context

A web client runs in a browser, which sends a request from another origin with a header of the client's own only after a preflight allows that header, and lets the client read, beyond a few that it always may, only the response headers that the API exposes. With origins listed in `CORS_ALLOWED_ORIGINS`, the API answers a preflight from a listed origin itself, with the headers of cross-origin resource sharing (CORS), as PLATFORM-058 says. The routes and the pipeline read headers that a browser doesn't set by itself, such as the conditions of a write or a read, the range of a download and the trace context, and answer headers, such as `Content-Location` and `Content-Range`, that a client acts on.

The alternative was a shorter list of the headers that a preflight allows and that a listed origin may read. Under it, a browser couldn't revalidate or resume a download, or send its trace state.
Nor could it name an upload's file. <!-- part: files -->
Nor could it send a batch of telemetry in gzip. <!-- part: client_telemetry -->

## Decision

A listed origin's preflight allows the request headers that a route or the pipeline reads and that a browser doesn't set by itself, which the platform spec names in its Browsers paragraph and the paragraphs after it, and a listed origin may read the response headers that the same paragraph names, those that a client reads, such as `Content-Location` and `Content-Range` (PLATFORM-058, [platform spec](../spec/platform.md#request-pipeline)). A listed origin is trusted with credentials already: it may send the API's cookies and read its responses (PLATFORM-058).

## Consequences

- A web client of a listed origin can revalidate and resume a download, and send its trace context, as a client that sets its own headers can.
- A header that a route or the pipeline comes to read, or a response header that a client comes to read, is added to the lists, or a browser can't send or read it.
- An origin that isn't listed gets no CORS header, whatever the lists hold.

## Status

Accepted.
