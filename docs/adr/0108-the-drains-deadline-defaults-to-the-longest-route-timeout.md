# ADR-0108: The drain's deadline defaults to the longest route timeout, 60 seconds

## Context

When a replica stops, as a deploy stops the old ones, it drains the requests in flight up to a deadline, then ends them (OPS-06). A deadline shorter than a route's timeout cuts short a request that its route would let finish.
An upload, whose route runs for up to 60 seconds, held the longest timeout of a route of the template. <!-- part: files -->

The alternative was uploads that a client resumes, which every client and the API would need a protocol for. <!-- part: files -->

## Decision

The drain's deadline, `SHUTDOWN_DRAIN_SECONDS`, defaults to 60 seconds, the longest timeout of a route of the template, and startup refuses a shorter one. The reference deployment sets it so, with its replicas' grace period at 90 seconds. A deploy then cuts short no request that its route would let finish.
That timeout is an upload's. A fork that keeps no upload keeps the 60 seconds, which cost its deploys nothing, since a deploy waits for the drain only as long as requests are in flight. <!-- part: files -->

## Consequences

- A deploy waits up to 60 seconds for the old replicas' requests, and the replicas' grace period holds the drain, with margin.
- A download streams for as long as its client takes to read it, so the deadline may still cut a long one short.
- The deadline counted the route's timeout alone, not the waits that a request makes outside it.

## Status

Superseded by ADR-0226.
