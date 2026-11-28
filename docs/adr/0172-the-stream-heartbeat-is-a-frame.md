# ADR-0172: The stream's heartbeat is a frame of its own

## Context

A stream of server-sent events (SSE) can stay quiet for a long time, and a connection can die without either end being told. A heartbeat keeps the proxies in front of the API from closing a connection that carries nothing else, and should also tell a client that its connection is alive, so the client can tell a dead connection from a quiet one and open the stream again.

The alternative was an SSE comment, which the HTML standard suggests against proxies. The same standard has a parser of server-sent events ignore a comment, as a browser's `EventSource` does, so the code of a client that reads the stream through one never sees it, and couldn't tell a dead connection from a quiet one. Anthropic's Messages API, for one, sends `ping` events in its streams.

## Decision

- Each stream sends `stream.beat`, a frame of the stream's own, every `STREAM_HEARTBEAT_SECONDS`, whether or not events come meanwhile. Its payload is `{}`, and it has no `id`, so a client's `Last-Event-ID` never moves on it (REALTIME-003).
- The stream's `stream.opened` gives the interval as `heartbeat_seconds`, since a deployment sets it (REALTIME-003).
- The event catalog documents `stream.beat` with the stream's other frames (REALTIME-008).

## Consequences

- A client that receives no frame for longer than the interval, with a margin for the network, takes the connection for dead and opens the stream again, whatever it reads the stream with (realtime spec, "Design").
- A client assumes no interval: each stream tells its own.
- A deployment keeps the setting below the idle timeout of each proxy in front of the API, since the heartbeat is what keeps a quiet connection open.

## Status

Accepted.
