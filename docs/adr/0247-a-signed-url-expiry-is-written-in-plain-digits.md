# ADR-0247: A signed URL's expiry is written in plain digits

## Context

A signed URL carries `expires`, the Unix time in seconds at which it stops working, and its signature covers the path, the session and that time (PLATFORM-080). The route read `expires` with the parser of a 64-bit integer of Rust's standard library, so `%2B1800000000` and `01800000000` read as the time that a signature covered, and authenticated, though no signed URL gives a query written so.

The alternative was to keep taking every text that Rust's parser of a number takes, where a list's `limit` takes digits alone (ADR-0240).

## Decision

A signed URL's `expires` is written in digits alone, with no sign and no leading zero. A time written otherwise, such as `+1800000000` or `01800000000`, answers 401 `request.unauthenticated`, as a query without all three of the URL's parameters does (PLATFORM-080).

## Consequences

- A time has one written form, the one that `SignedUrls::sign` gives, so a signature authenticates no other spelling of it.
- A malformed time answers `request.unauthenticated`, not `request.signed_url_expired`, so a client doesn't take it for a URL to fetch again.

## Status

Accepted.
