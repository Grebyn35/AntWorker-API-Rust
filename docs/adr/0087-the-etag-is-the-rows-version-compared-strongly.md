# ADR-0087: The `ETag` is the row's version, compared strongly

## Context

An update of an editable resource that carries `If-Match` with a stale `ETag` fails, so that concurrent edits can't silently overwrite each other (API-13). The `ETag` needs a value that every edit changes, and the update needs a reading of `If-Match` and an answer for a mismatch that every editable resource shares.

The alternatives were:

- A code of each module for a mismatch, which every editable resource would repeat.
- A 400 for a malformed `If-Match`, a code that RFC 9110 doesn't ask for, and that a client can't act on otherwise than on a mismatch.
- Weak comparison, which RFC 9110 forbids for `If-Match`.

## Decision

- An editable resource's `ETag` is its row's `version`, quoted, a strong entity tag, which every response that answers the resource carries, its create's included (PLATFORM-071).
- `platform`'s `IfMatch` reads `If-Match` as RFC 9110 does, with strong comparison, so a weak tag, or a value that the API never sent, names no version ([platform spec](../spec/platform.md#preconditions)).
- The module's update keeps its statement to the versions named (DATA-18), and a mismatch answers the platform's 412 `request.precondition_failed`, which ERR-02 gives the `request` namespace, listed on every operation that documents `If-Match` (ERR-13).
A resource that has no row until its first change, as a user's consent to the telemetry of their clients has, has version 0 until that change commits. <!-- part: client_telemetry -->

## Consequences

- A client handles one code for a stale version, whichever resource it edits.
- Of the entity tags that `If-Match` lists, only a current version's own, character for character, passes, so a client sends back the `ETag` it received.
- An update without `If-Match` applies as sent.

## Status

Accepted.
