# ADR-0235: An email address's schema has no format

## Context

Each length, pattern and closed set that the API document gives a field of a JSON request body is one that the body's conversion refuses a value outside of (API-10, ADR-0231). The conversion takes an email address that the HTML standard's `<input type="email">` takes, once trimmed and lowercased (ACCOUNTS-002). The JSON Schema `format: email` refuses some of those addresses, such as one whose local part holds more than 64 characters, one with a dot first, last or doubled in it, or one with spaces around it, so a document that gave the address that format would state a bound that the API doesn't hold.

The alternative was a conversion that refuses those addresses too. It would change which addresses an account may hold, a change of the guarantee that ACCOUNTS-002 states.

## Decision

The API document gives an email address's schema no `format`, and its description cites ACCOUNTS-002, the behavior that the conversion follows (API-10).

## Consequences

- Which addresses an account may hold stays as ACCOUNTS-002 states it.
- A client reads the address's length in the document and the rest of its form in ACCOUNTS-002, which no keyword of the schema states.
- API-10's generated test can't take the address's form from the schema, so it knows an address's field by its reference to the schema `EmailAddress`.

## Status

Accepted.
