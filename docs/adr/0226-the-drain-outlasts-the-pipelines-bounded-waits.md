# ADR-0226: The drain outlasts each request's route timeout and the pipeline's bounded waits

## Context

On a shutdown signal the instance drains requests up to a deadline, so that a deploy cuts short no request that its route would let finish (OPS-06). The deadline was the longest timeout of a route (ADR-0108). A route's timeout starts inside the router, though: the IP limit's count waits for the database before it, and the check of a caller who is gone after it. A request accepted just before the signal, whose count waited, could still be cut short before its route's timeout ended. What those two waits lasted rested on the database driver, whose waits for a statement bound no database that stops answering.

Two alternatives were considered:
- Counting the driver's waits into the drain: 125 seconds, which rest on how the driver sends a statement, in two exchanges each under the statement's timeout, still bound no database that stops answering, and let a request wait 65 seconds at the IP limit before a route's timeout of 10 starts.
- A bound on the two waits shorter than the pool's wait for a connection, which would fail counts that the pool could still serve.

## Decision

Each of the pipeline's own waits for the database outside a route's timeout, the IP limit's count and the check of a caller who is gone, has a bound of its own, the pool's 5 seconds for a connection (OPS-07). A count that outlasts it answers the internal error, and a check that outlasts it leaves the request's answer as it was (PLATFORM-097).

The drain's deadline, `SHUTDOWN_DRAIN_SECONDS`, defaults to 70 seconds, the longest timeout that a route may have, 60 seconds, plus the two bounds, and startup refuses a shorter one (OPS-06, the platform spec's "Readiness and shutdown"). The reference deployment sets it so, with its replicas' grace period at 90 seconds. This replaces ADR-0108.

## Consequences

- A deploy cuts short no request that its route would let finish, but a download, whose bytes stream for as long as its client takes to read them, and which its client resumes from another instance (OPS-06).
- A database that stops answering holds a request at the IP limit, or at the check of a caller who is gone, for at most 5 seconds.
- Every deployment's grace period has to cover the 70 seconds, the shutdown delay, the jobs' releases and the flush of telemetry.
- A deploy waits for the drain only while requests are in flight, so a longer deadline costs a deployment whose requests end quickly nothing.
- An upload's timeout is the longest of a route's, and a fork that keeps no upload keeps the 70 seconds, which cost its deploys nothing. <!-- part: files -->

## Status

Accepted.
