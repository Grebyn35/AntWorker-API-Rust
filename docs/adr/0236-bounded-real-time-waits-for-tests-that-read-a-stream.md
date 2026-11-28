# ADR-0236: Bounded waits on the real time for tests that read a stream

## Context

Waits for a time to pass go through `platform`'s clock, which the tests control (CODE-06), and tests never sleep or act after a time that they guess (TEST-06). The end-to-end test of a deploy with an open stream reads the stream on a thread of the test, as a client does, and waits for the frames that the deploy must deliver. A wait there with no bound never ends when the deploy loses an event, since the stream's heartbeats (REALTIME-003) keep the client's reads alive, so a lost event would hang the test rather than fail it.

Two alternatives lost. Bounding the wait by a count of heartbeats is a count of polls, which TEST-06 bans, since it bounds no time. Reading the stream from a shell in the test environment, as other end-to-end tests ask another system for its state, would rewrite the test's client.

## Decision

CODE-06 names the waits on the real time that it admits beside the clock's `sleep`: the watch of the tests' telemetry (TEST-06), and the waits of two end-to-end tests whose client reads a stream on a thread of the test, each at most a minute.
- The test of a deploy with an open stream waits at most a minute for each frame that it awaits, so an event that the deploy loses fails the test (REALTIME-004).
- The test of the proxy's own line of a response that a replica ends short waits at most a minute for the stream's opening, then at most a minute for its client to end (OBS-04).

TEST-06's item of the end-to-end tests' waits names both tests.

## Consequences

- A lost event fails the deploy's test within a minute of the frame that it awaited, rather than hanging it.
- A minute is a bound that a slow enough machine could pass on a correct run, the risk that TEST-06 otherwise rules out. It is taken for these waits alone, each of which CODE-06 names.
- A new wait on the real time needs CODE-06 to name it.

## Status

Accepted.
