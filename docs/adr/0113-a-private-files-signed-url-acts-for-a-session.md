# ADR-0113: A private file's signed URL acts for a session

## Context

A client puts a file's link where it can't send a credential with the request, such as an `<img>`'s `src` or a link that the operating system opens, so a private file's download takes a signed URL in place of one (ADR-0061). What a leaked URL gives, and how a client gets one, follow from how it is signed and what it proves.

The alternatives were:

- a route that issues a URL for one file, which a list of images would call once per image;
- a URL that its signature alone proves, which would work for its hour after its user lost access to the file (ADR-0005).

## Decision

A private file's signed URL is its download's path with the session that it acts for, the time at which it stops working, an hour ahead, and a hash-based message authentication code (HMAC) under `HMAC_KEY` of the path, the session and the time (PLATFORM-080). The download authenticates the session, which must still last, and authorizes its user as it does any caller of the route, so a URL gives only what its user may still do, for one file (FILES-022). Each file that a route answers carries its link, `content_url`, and when it expires, `content_url_expires_at` (FILES-021).

## Consequences

- Losing access to the file, the end of the session, or the file's deletion ends a URL at once.
- A URL that leaks, as into a log or a copied link, works for anyone only while its hour, its session and its user's access all last, and for that one file.
- A client that needs a fresh link reads the file, or its list, again.
- Each download through a signed URL reads its session, as a request with an access token does.
- Changing `HMAC_KEY` ends every signed URL.

## Status

Accepted.
