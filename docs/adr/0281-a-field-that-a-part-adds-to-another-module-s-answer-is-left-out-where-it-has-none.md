# ADR-0281: A field that a part adds to another module's answer is left out where it has none

## Context

One client serves every fork, whatever parts it keeps: a fork without a part answers without the part's member of the capabilities' `features`, and a client learns from its absence that the API lacks the part (ADR-0118). A part may also add a field to the answer of a module that a fork keeps without it, which that fork's answers lack.
`files` adds `avatar_url` to a profile and to a member, and `picture_url` to a workspace. <!-- part: files -->

The document required such a field where every response of the template holds it, as it requires every field that a response always holds, a field that may be `null` among them (API-05), so `features` required each of its members. A client built against the template's document would read the answers of a fork without a part as answers that the document doesn't allow, its capabilities first. The client's issue that found it (#98, its fourth point) asked for the schema and the description of `features` to say the same.
`avatar_url` and `picture_url` were `null` where there was no picture. <!-- part: files -->

The alternatives were:

- **Each field required, and the description saying that a fork's answers lack it.** The document would allow no answer of a fork without the part, which a client that checks an answer against the document refuses.
- **Each field optional, and `null` where it has no value.** A field that may be `null` is one that every response holds, which API-05 requires and `check-openapi` checks; such a field would be the one exception, with two ways of saying that it has no value, and nothing in the document by which the check could tell it from a field that a module forgot to require.

## Decision

A field that a part adds to an answer that a fork without the part still gives is one that a response may leave out (API-05): its schema doesn't require it, and it is never `null`. An answer leaves it out where it has no value, and a fork without the part leaves it out always. So `features` requires only `email`, which no part holds.
`avatar_url` and `picture_url` are absent where there is no picture (ACCOUNTS-011, WORKSPACES-010, WORKSPACES-022). <!-- part: files -->

`check-removable` holds it: on each run's copy, it fails on a property that the repository's document requires of a schema that the copy's document holds without that property, as ARCH-07 says which schemas it reads. <!-- part: removal -->

## Consequences

- A client built against the template's document reads the answers of a fork without a part, the capabilities first.
- A client reads an absent `avatar_url` or `picture_url` as no picture, where it read `null`. <!-- part: files -->
- A fork's own part that adds a field to another module's answer leaves it out where it has none too, and `check-removable` fails on one that its document requires, once the fork's runs remove the part. <!-- part: removal -->
- No final release held these fields as required, so the change is no breaking one (API-18).

## Status

Proposed.
