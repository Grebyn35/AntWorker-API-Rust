# ADR-0201: An event's trace ID reaches its publisher's streams alone

## Context

An event's frame carries the trace ID of the request that published it, so that a client can tell the echo of its own request among the events it receives. Carried on every stream that receives the event, the ID tells other users more than the event does. A member who read another user's trace ID could tell which events one trace published, and so whose they are once one of them names its user, which the workspace's log tells only its readers (SEC-18). And they could send requests of their own under it, since a valid `traceparent` continues its trace (PLATFORM-041): a client that skips the echo of its own requests by their trace ID would take those events for its own, and the member's spans would stand in the other user's trace.

The alternatives were:

- the ID on every stream that receives the event, with those limits documented;
- no trace ID on any event's frame, which would leave a client no way to tell the echo of its own request.

## Decision

An event's frame carries the trace ID of the request that published it only on the streams of that request's user, as its session proved them, and every other stream reads null. So does every stream for an event that a job published, or that a request published whose caller no session proved, such as a sign-in (REALTIME-002, PLATFORM-095, SEC-19).

## Consequences

- A client still tells the echo of its own requests by their trace ID, on any of its user's streams.
- No frame gives a user the trace ID of another user's request.
- An event that a job published carries no trace ID on any stream.
- Each event records its publisher, the user whose `Principal` opened the unit of work that published it, which the stream compares with its caller.

## Status

Accepted.
