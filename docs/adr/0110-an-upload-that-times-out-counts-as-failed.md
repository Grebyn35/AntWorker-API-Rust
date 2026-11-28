# ADR-0110: An upload that times out answers `request.timed_out` and counts as failed

## Context

An upload's scan and its write run within the upload route's 60 seconds (PLATFORM-074), each with a wait of its own for the scanner and the bucket. A body that came slowly leaves them less of that time, so the route's timeout can pass before either ends, and before the scanner's or the bucket's own 503 could answer. Each upload that reaches the check of its bytes is counted by how it ended (FILES-013), and an upload that the timeout ended was counted under no outcome.

The alternative was to bound the scan and the write by the time that the request has left, which would carry the request's start into the service, for another code on the same 503.

## Decision

An upload whose route's 60 seconds pass before its scan or its write ends answers the route's 503 `request.timed_out` (PLATFORM-042), as FILES-005 and FILES-012 say, and counts in `files.uploads` as `failed` (FILES-013), so that every upload that reached the check of its bytes counts once, whatever ends it.

## Consequences

- The scanner's, the bucket's and the route's timeouts each answer 503 with `Retry-After`, so a client acts alike on each.
- The scan and the write keep their own fixed waits, 30 seconds for the scan and 15 for the write, whatever time the request has left.
- `files.uploads` counts an upload that ran out of time as `failed`, with those that the scanner or the bucket failed, and doesn't tell them apart.

## Status

Accepted.
