# ADR-0233: A list's cursor carries an unkeyed digest of its route

## Context

A list's cursor names where the next page starts: the last item's sort key and ID, beside the first bytes of its route's digest, so that a cursor from one route isn't read as another's ([platform spec](../spec/platform.md#lists)). A client could still build a cursor that a route takes, since anyone can compute a route's digest, and the question was whether the API should refuse every cursor that it didn't give.

The alternative was a keyed digest, which only the API could compute. Each list route would need a key, and the key would guard no row: a cursor that a client builds moves its page only within the rows that the caller may list anyway.

## Decision

A list's cursor carries an unkeyed digest of its route. A cursor that another route answered, or whose text is of no cursor's form, is refused, and a client can build one that its route takes (PLATFORM-046).

## Consequences

- A cursor ties a page to its route, and a client that builds one reads no row that the route wouldn't list for it.
- A client can start a page after any key of the route's order.
- The API holds no key for its cursors, so nothing about them has to be rotated or kept secret.

## Status

Accepted.
