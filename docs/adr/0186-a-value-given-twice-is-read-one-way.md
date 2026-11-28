# ADR-0186: A value that a request gives twice is read one way

## Context

A request can give one value twice: a JSON body can name a member twice, a query can name a parameter twice, and a header can stand on several lines. Requirement 15.3.7 of the Application Security Verification Standard (ASVS) asks for defenses against such parameter pollution: two readers of one request that take different values of the same name, such as a proxy and the API, can each act on another value. Nothing stated what the API does with any of the three.

For headers, the alternative was to refuse a second line of `Authorization` or of `Idempotency-Key` with a 400. No other reader of those headers makes that necessary: the proxy acts on neither, so the API is each one's only reader.

## Decision

What a request gives twice is read one way, which PLATFORM-092 states: a JSON body that a route reads through `Json<T>` and that names a member twice is refused, a query parameter keeps its last value, and a header on several lines is read by its first, but for the three whose lines are read as one list.

## Consequences

- What the API does with each of the three is stated, and PLATFORM-092's tests send each.
- A client that sends a header twice by mistake is read by its first line rather than refused, and a refusal of a repeated header is a reader's own, where it needs one.

## Status

Accepted.
