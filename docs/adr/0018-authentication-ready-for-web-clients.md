# ADR-0018: Authentication that is ready for web clients

## Context

A client that sets its own headers, such as a desktop app, sends its access token in the `Authorization` header and keeps its tokens itself. A browser needs more: tokens in cookies that no script on its page can read, protection against cross-site request forgery (CSRF) once cookies authenticate, the headers of cross-origin resource sharing (CORS) for its origin, and a way to authenticate a stream's `EventSource` and an image's download, neither of which can send an `Authorization` header. A browser has no stable ID of its device to send at each sign-in either.

Web clients didn't have to be served at once, but nothing could preclude them. Had each handler read its own credential, or each route issued its own tokens, adding cookies later would change every one of them. The choice was to build at once the seams that cost little, so that what a browser needs is added in a few places rather than throughout the API.

## Decision

- A protected request is authenticated by its access token, from the Bearer header or, without an `Authorization` header, from the access cookie, through the one authentication extractor of `docs/architecture.md` §2 (AUTH-009).
- One function delivers a session's tokens, for a registration, a sign-in, a refresh and a proof that gives a session new tokens, in the body or as cookies (AUTH-015, the auth spec's "Token delivery").
- A device ID is optional: a sign-in that carries one ends the session that the device ID already had for its user, and a sign-in without one starts a new session (AUTH-008).
- A sign-in through a provider takes only a redirect uniform resource identifier (URI) that the provider's configured clients list, compared as AUTH-078 says (AUTH-081).
- What this left for later is built with the part it belongs to (ADR-0061): the cookies, CSRF protection and the allowlist of origins with `auth` (SEC-07, PLATFORM-058, PLATFORM-059), and a stream's authentication through the cookie with `realtime` (REALTIME-001).
- A private download's signed URL is built with `files` (PLATFORM-080, FILES-022). <!-- part: files -->

## Consequences

- A browser and a client that sets its own headers use the same routes.
- A client that keeps its tokens itself and names no device gets a new session at each sign-in, so it signs out before it signs in again, or leaves the old session to expire.
- A provider's code is exchanged only for a redirect URI that the deployment configured.

## Status

Accepted.
