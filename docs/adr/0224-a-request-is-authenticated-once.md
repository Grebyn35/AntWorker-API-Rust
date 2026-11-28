# ADR-0224: A request is authenticated once

## Context

A request reads its session once, as it is authenticated, before its service runs (ARCH-11). The session may end while the request still runs, as when another request ends it while this one waits for a lock, and nothing said whether the request then completes.

The alternative was a check of the session before each unit of work commits. It costs every write a query, and still leaves the moment between the check and the commit, unless a session's end waits for the requests in flight. That wait can deadlock: a request that holds its session's row while it waits for its user's turn meets a change of the password, which holds the turn and ends the user's other sessions.

## Decision

A request is authenticated once, before its service runs. A session that ends afterwards refuses each request that is authenticated once the end has committed, and the request that it authenticated before completes, as one that came just before the end does, unless its route reads its session again or a foreign key refuses a row of its (AUTH-009, SEC-06, PLATFORM-097).

## Consequences

- A request in flight may commit a change after its session has ended, as one that came a moment earlier would.
- A write pays for no check of its session before its commit, and a session's end needs no wait for the requests in flight, the wait that could deadlock.
- A route that must not complete once its session has ended reads the session again, as AUTH-016's does.

## Status

Accepted.
