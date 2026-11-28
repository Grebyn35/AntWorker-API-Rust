# ADR-0245: A request to invite takes If-Match for the invitation it refreshes

## Context

A request to invite an address that holds an invitation to the workspace already refreshes that invitation in place, an update that answers 200 with it (INVITATIONS-003, API-03). An update whose `If-Match` is stale fails with 412 (API-13), while the route read no `If-Match`, so the rules and the code disagreed.

Two alternatives lost. A rule that excepted the refresh from the updates that take `If-Match` would narrow API-13. An `If-Match: *` that failed where no invitation is would read the header in two ways, where PLATFORM-071 reads it in one.

A keyed retry raised a further question. The retry of a refresh that committed names a version that the refresh itself moved, so a 412 there would fail every such retry, and a fingerprint that covered the header would change API-12 to tell apart retries that differ in the header alone.

## Decision

A request to invite that carries an `If-Match` other than `*` alone refreshes the address's invitation only at a version that the header names, and creates none: a stale tag, and a tag for an address that holds no invitation there, answer 412 `request.precondition_failed` and change nothing (INVITATIONS-018, API-13). `If-Match: *` alone does as no header (PLATFORM-071).
- The limit's 429 (INVITATIONS-009), the 409 for a member (INVITATIONS-002) and the 403 for a role that the caller may not offer (INVITATIONS-014) come before the 412.
- A keyed retry answers its stored result before the header is read, whatever the header names, since the fingerprint covers no `If-Match` (PLATFORM-036, API-12).

## Consequences

- A member who sends the tag of the invitation as they read it can't overwrite a refresh that another member made meanwhile.
- A request with a tag never creates an invitation, so a client that meant to refresh one learns that it is gone.
- Two requests under one key that differ in their `If-Match` alone count as the same request.

## Status

Accepted.
