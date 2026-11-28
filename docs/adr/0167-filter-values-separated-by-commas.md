# ADR-0167: A list's filter takes several values in one parameter, separated by commas

## Context

Some of a list's filters take several values, such as the actions of an audit log's entries, and a list keeps the items that match any one of them (AUDIT-009). A query string can carry several values in two ways: one parameter that holds them all, or the same parameter repeated once for each value, which is OpenAPI's default for an array. The API reads a query's parameters through `Query<T>`, which reads each parameter as one value.

The alternative was the parameter repeated once for each value. `Query<T>` would have to collect a repeated parameter into an array for some parameters and not for others: a second way to read a parameter, for values that never hold a comma.

## Decision

A list's filter that takes several values takes 1 to 50 of them in one parameter, separated by commas (PLATFORM-088). `platform::lists::values` reads each value through the route's own parse, and the parameter's documentation is an array in OpenAPI's style `form` without `explode`, which a client's generator sends as one parameter (platform spec, "Lists").

## Consequences

- Every parameter is read one way, as one value, and a parameter given twice keeps its last value (PLATFORM-092).
- A filter of several values takes only values that hold no comma, such as IDs and the API's own names.
- A client built from `openapi.json` sends the values as the API reads them.

## Status

Accepted.
