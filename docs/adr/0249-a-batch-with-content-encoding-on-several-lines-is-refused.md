# ADR-0249: A batch whose Content-Encoding stands on several lines is refused

## Context

A route of the clients' telemetry reads its body as a batch through `Batch::read`, which inflates a body whose `Content-Encoding` is `gzip`, and the batch then goes on to the collector (PLATFORM-090, CLIENT_TELEMETRY-006). A header that a request holds on several lines is read by its first, unless its reader refuses it on several (PLATFORM-092). Read so, a body under two lines of `gzip`, which HTTP reads as compressed twice, was inflated once and sent on.

The alternative was to read the first line alone, as PLATFORM-092 reads a header by default.

## Decision

A batch whose request holds `Content-Encoding` on more than one line answers 400 `request.invalid_body`, whatever the lines hold, and reaches neither the collector nor a budget (PLATFORM-090, CLIENT_TELEMETRY-006).

## Consequences

- No body that names its encoding on two lines goes on to the collector.
- A request whose two lines both say `identity`, which could be read as it is, is refused too: the rule reads the number of lines, not what they hold.
- PLATFORM-092's default stays, and `Batch::read` is one reader that refuses a header on several lines.

## Status

Accepted.
