# ADR-0174: A user's consent to their clients' telemetry is a resource of its own

## Context

A user's clients send their telemetry only while the user consents, and the API enforces it (ADR-0122). Each of the user's clients has to read the consent, and the user chooses it on any of them. The consent belongs to `client_telemetry`, in a table of its own, which `accounts` and `auth` don't know of (ADR-0122). The question was the consent's contract: where a client reads it, what a user who never chose reads, and what a choice tells the user's other devices.

The alternatives:

- The consent in `GET /v1/users/me` and in each session's response, which would have `accounts` and `auth` know the part.
- A row for every user, created at registration, which would too.
- A consent whose absence answers 404: a 4xx, whose trace the collector keeps (OBS-08), for most users' first read of it.
- An event whose payload doesn't hold the consent, which each of the user's other devices would follow with a read.

## Decision

- The consent is the resource `/v1/users/me/telemetry-consent`, `{"consented": <boolean>}`, which a client reads once its user has signed in, and which a `PUT` of it whole chooses, with an optional `If-Match` (CLIENT_TELEMETRY-001, CLIENT_TELEMETRY-002).
- A user who never chose has no row, and reads `false` at version 0, whose `ETag` is `"0"`, until their first choice (CLIENT_TELEMETRY-001).
- Every choice writes, records `telemetry_consent.updated` in the user's own log and publishes the user event `telemetry_consent.updated`, whose payload holds the consent, even a choice of the consent that is stored (CLIENT_TELEMETRY-002).

## Consequences

- A user consents to nothing until they choose to, and a user who never chose costs no row.
- A choice made on one device reaches the user's others through their streams, without a read, since the event reaches only the user's own streams (SEC-19).
- The user's own log holds each choice they made, which tells them when they consented.
- A fork without the part keeps nothing of the consent in `accounts` or `auth`.

## Status

Accepted.
