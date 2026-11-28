# ADR-0112: A download serves byte ranges, so a cut download resumes

## Context

A file's download streams its bytes for as long as its client takes to read them, so a deploy's drain, whose deadline defaults to 70 seconds (ADR-0226), may cut a long one short on a slow link (OPS-06). Its client would then start again from the first byte.

The alternative was to redirect each download to a URL that the bucket's provider signs, which no deploy would touch, at the cost of the API's sandbox headers on what it serves (SEC-11), of a URL that works for minutes after its holder loses access (ADR-0005), and of a bucket that every client reaches.

## Decision

Every download of a file comes from the API, and serves byte ranges as RFC 9110 defines them, with an `ETag`, the file's ID, which names its bytes, since an ID's bytes never change (PLATFORM-081, FILES-009). A download that a deploy's drain cuts short resumes from another replica, with a `Range` for the bytes its client lacks, and OPS-06 allows that one cut (the files spec's Downloading).

## Consequences

- A download carries the API's sandbox headers, and a caller who loses access is refused at their next request, a resumed range's included.
- A client that downloads large files sends a `Range` for the rest of one that was cut, as a browser's download manager does.
- Every byte that a client receives passes through a replica, so the bucket needs no address that clients reach.
- The bucket reads only the range that a request asks for.

## Status

Accepted.
