# ADR-0229: Adding an identity is an action, not a create

## Context

A `POST` either creates a resource or runs an action on a named sub-resource (API-03), and a create answers 201 with a `Location` and the created resource (API-04). Adding a password to one's account, `POST /v1/users/me/identities/password`, and linking a provider's identity, `POST /v1/users/me/identities/provider`, each add an identity and answer 200 with the account's identities (AUTH-086, AUTH-087). No rule said which of the two they are, and no route reads one identity: the identities are read together (AUTH-085).

The alternative was to treat both as creates, answering 201 with the list's address as their `Location`, which names no resource of their own.

## Decision

Adding a password and linking a provider are actions on a named sub-resource, which answer 200 with the account's identities (API-03, AUTH-086, AUTH-087): no route reads one identity, so a create would have no resource of its own to answer, nor a `Location` for one (API-04).

## Consequences

- A client that adds an identity gets back all of the account's identities, in the shape that a read of them answers.
- Neither route answers a `Location`, and a client reads an identity only within that list.

## Status

Accepted.
