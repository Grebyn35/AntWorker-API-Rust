# ADR-0240: A list's limit is written in plain digits

## Context

A list's `limit` is a number from 1 to 100 (API-06), and query parameters are strict (API-09). The route stripped a sign from the text and parsed the rest with the integer parser of Rust's standard library, so `+5` and `005` read as 5: forms that the parameter's schema, an integer, doesn't name.

The alternative was to keep taking a `+` and leading zeros, which the schema doesn't name, while API-09 holds query parameters strict.

## Decision

A list's `limit` is written in digits with no leading zero, after a `-` or nothing (PLATFORM-046). Other text, such as `+5` or `005`, answers 400 with the code `invalid`, while a number outside the range, such as `-1` or `0`, answers the code `out_of_range` (API-06).

## Consequences

- Each limit has one written form, the one that the schema names.
- A client learns of a limit that isn't a number apart from one outside the range.
- A client that sends `+5` or `005` is refused, where it was served before.
- The numbers that settings hold take one written form too, with no sign at all (ADR-0241).

## Status

Accepted.
