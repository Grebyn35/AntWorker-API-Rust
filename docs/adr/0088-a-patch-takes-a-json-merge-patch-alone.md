# ADR-0088: A `PATCH` takes a JSON Merge Patch alone

## Context

A `PATCH` updates part of a resource using JSON Merge Patch, whose media type is `application/merge-patch+json` (API-03, RFC 7396). The route needs an extractor that reads that body, and its request type has to say which members a patch may hold.

The alternatives were:

- `Json<T>` accepting both media types, `application/json` and the merge patch's. `check-openapi` refuses a `PATCH` that documents any media type but `application/merge-patch+json`.
- Every member of a patch optional, which leaves an empty patch to specify and test before any client needs one.

## Decision

A `PATCH` takes its body as `application/merge-patch+json` alone, through `platform`'s `MergePatch<T>`, and a request type may require a member while it is the resource's only editable one, as a workspace's rename requires `name` (PLATFORM-049, [platform spec](../spec/platform.md#request-pipeline)). A resource that gains a second editable member makes each member of its patch optional (ADR-0151).

## Consequences

- The document gives each `PATCH` one media type, which `check-openapi` holds it to (API-03).
- A body sent as `application/json` to a `PATCH` answers 400 `request.invalid_body` (PLATFORM-049).
- No resource has an empty patch to specify or test while it has one editable member.

## Status

Accepted.
