# ADR-0025: Input becomes domain types at the boundary

## Context

Values reach the API by several paths: a request's body, query and headers, an OAuth provider's answer, the configuration, a subcommand's arguments. When validation is spread over the extractors, a module of checks and the services, a value that arrives by one path skips a check that another path makes, the same thing is stored in two forms, such as an address in mixed case and in lower case, and one rule is checked in two places that drift apart.

The alternative was a validation crate, whose annotations check a request's fields (architecture §10). It checks what a request sends, but the services still take raw strings, which a job, a provider or another caller can hand them unchecked.

## Decision

Parse, don't validate:

- A request's JSON body deserializes into a request type that refuses unknown fields (API-08), and the route converts its input into the domain types that its service takes, such as `EmailAddress`, `DisplayName` and `WorkspaceName`, which normalize and check their values as their specs say (API-10). Services, and the values that an email is rendered from, take domain types, never raw strings for values that have one (API-10).
- A value's rules of length, format and content live in its domain type alone, not in a `CHECK` constraint of the schema (DATA-04), and its limits stand in the OpenAPI document's schema of every field and parameter of its type (API-17).
- A request that the conversion refuses is answered with every value of its body, or of its query, that it refused, each with its field and its code (API-07, API-10).
- `EmailAddress` and `Secret` redact their values when formatted (OBS-04, SEC-01).

## Consequences

- A value can't reach a service unchecked, whatever its source.
- Each limit is defined once, on its type, and a client reads it in the contract.
- What a type normalizes is its own, as its spec says: a display name is trimmed and normalized to Unicode Normalization Form C (NFC) (ACCOUNTS-003), while a password is taken as given (AUTH-003).
- Every value with rules of its own needs a type, which is more code than an annotation on a field.

## Status

Accepted.
