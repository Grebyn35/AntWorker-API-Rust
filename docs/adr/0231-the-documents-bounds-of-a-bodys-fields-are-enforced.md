# ADR-0231: The document's bounds of a body's fields are the ones the API refuses

## Context

The API document gives fields of the JSON request bodies lengths, patterns and closed sets (API-17), and a client may check a value against them before it sends it. Some of those bounds were stated and not held. A `provider` outside its schema answered 404 as an unknown provider, a `redirect_uri` was held to its 2,048 characters only through the providers' list of clients, so a longer one could reach the exchange, and an email address, a name and a list's search were counted only once normalized, so a text longer than its bound as given was taken.

The alternative was to keep bounds that the document states and the API doesn't hold, or to state them as they were held, such as text bounded only once normalized. Either leaves a client that checks a value against the document unable to rely on it.

## Decision

Each length, pattern and closed set that the document gives a field of a JSON request body bounds what the body's conversion takes: the conversion refuses a value outside it with 400 at the field (API-10). A generated test sends each such field values outside its bounds (API-10). So:
- A `provider` that isn't of its schema's form answers 400 with `invalid_provider`, and one of that form that names no provider keeps its 404 (AUTH-100).
- A `redirect_uri` longer than 2,048 characters answers 400, whatever its provider (AUTH-100).
- An email address, a display name, a workspace's name and a list's search are counted as given, and again once normalized (ACCOUNTS-002, ACCOUNTS-003, WORKSPACES-002, PLATFORM-047).

## Consequences

- A value of a JSON body's field outside a bound that the document gives is refused at the field, so a client that checks the value against the document can rely on what it reads there.
- A bound added to the document needs the conversion to refuse it, or the generated test fails.
- The document gives an email address no `format`, since `format: email` refuses addresses that the conversion takes (ADR-0235).

## Status

Accepted.
