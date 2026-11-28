# ADR-0228: A tie of buckets names the one whose window ends last

## Context

A response other than a 5xx to a request that rate limits counted carries the `RateLimit` and `RateLimit-Policy` headers of one bucket, the one that decided the response: the one that refused the request, or else the one with the fewest requests left (API-15, PLATFORM-056). A request may be counted in several buckets, such as the IP limit's, the user limit's and a per-action limit's, and two of them may each refuse it, or have as few requests left. The code took the one whose window ends last, and no statement said which one a response describes.

The other choices were the other buckets of the tie, such as the one whose window ends first. A client that waited for that window to end could meet the refusal of another bucket of the tie.

## Decision

Of several buckets that refused a request, or that have as few requests left, a response describes the one whose window ends last, so a client that waits for it waits long enough (PLATFORM-056). A 429's `Retry-After` gives the whole seconds until that bucket's window ends.

## Consequences

- A client that waits as a response's headers say waits until every bucket of the tie has started a new window.
- A client may wait longer than one of the tied buckets needed, since the headers describe one bucket alone.
- A response's headers name the bucket that decided it, and a client learns nothing of the others that counted the request.

## Status

Accepted.
