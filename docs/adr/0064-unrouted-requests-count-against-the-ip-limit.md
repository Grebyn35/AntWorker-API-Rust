# ADR-0064: A request that no route serves counts against the IP limit

## Context

The IP limit counts requests in a bucket of their client IP, before authentication (PLATFORM-054). A request that no route serves, for a path that no route has or a method that its route doesn't take, could get its 404 or 405 before the limit counts it, or after.

Counting only the requests that a route serves would have moved the IP limit inside the router. It lost on two counts: a flood of a served route costs the database the same, and one rule for every request stays simpler. Counting first also makes probing for paths count against the prober's own limit.

## Decision

A request that no route serves counts in its client IP's bucket, as PLATFORM-054 counts every request but those it names, and gets its 404 or 405 problem, or the cross-site check's 403, once the IP limit has counted it and let it pass (OPS-07). It has no route group's timeout, and the IP limit's count has a bound of its own (OPS-07).

## Consequences

- Scanning for paths uses up the scanner's own limit, and once the scanner's bucket is full, its requests are answered 429 in place of 404.
- Each request that the limit counts is a write to the database, whether a route serves it or not (platform spec, "Rate limits").
- The IP limit stays in the pipeline before routing (architecture, §6), so a route that a fork adds is counted with no code of its own.

## Status

Accepted.
