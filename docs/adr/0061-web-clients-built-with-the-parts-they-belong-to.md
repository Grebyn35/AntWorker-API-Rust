# ADR-0061: Web clients are supported, each mechanism built with its part

## Context

ADR-0018 made authentication ready for web clients, but left what a browser needs for later: a cookie that carries a browser's tokens, protection against cross-site request forgery (CSRF) once cookies authenticate, an allowlist of the origins that cross-origin resource sharing (CORS) admits, and a way to authenticate a stream, whose `EventSource` can't send an `Authorization` header.
It left signed URLs for private downloads for later too. <!-- part: files -->
Web clients are to be supported beside clients that set their own headers, such as a desktop client, and the question was when to build each piece.

Building them after the API, as ADR-0018 left them, lost on cost. Sign-in, refresh and sign-out are designed in one step anyway. CSRF protection that exists before most routes are added needs no check against every built route afterwards. A stream built for both transports at once is built once. And each fork made before a later addition would port it by hand (ADR-0029).

## Decision

Each piece is built with the part it belongs to, rather than after the API:

- With `auth`, the cookie and what guards it. Credentials arrive in the Bearer header from a client that sets its own headers, or in an `HttpOnly` cookie from a browser, which holds its tokens only in cookies that no script reads (AUTH-009, AUTH-015, SEC-07). The request pipeline refuses an unsafe request from an origin that `CORS_ALLOWED_ORIGINS` doesn't list, or one that a session cookie authenticates without an `Origin`, and gives the headers of CORS only to a listed origin (PLATFORM-058, PLATFORM-059).
- With `realtime`: a browser's stream authenticates through the same cookie (REALTIME-001).
- With `files`: a download takes a URL signed for a session in place of a credential (PLATFORM-080). <!-- part: files -->

## Consequences

- The desktop client keeps the Bearer header, beside a browser's cookie.
- The cross-site check is part of the request pipeline, so a route that a fork adds is guarded with no code of its own.
- No fork of the template has to add a browser's transport by hand.

## Status

Accepted.
