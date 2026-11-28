# ADR-0131: An hourly job deletes the sessions that stopped lasting

## Context

A session whose refresh token or absolute lifetime has expired signs nothing in again, yet its row holds its device's name, which is personal data. Kept until the account's deletion, the rows would grow with every sign-in without a device ID, since only a sign-in with one replaces its device's session (AUTH-008).

The alternative was to keep every session's row until its account's deletion.

## Decision

The periodic job `auth.expire_sessions` deletes, every hour, across every user, the sessions that stopped lasting, with their devices' names (AUTH-047). Until it deletes a session, its expired refresh token answers 401 `auth.session_expired` (AUTH-011), and its expired access token 401 `request.access_token_expired` (AUTH-009); after it, either token names no session, and answers as an unknown one does.

## Consequences

- A session's row, with its device's name, goes within about an hour after the session stops lasting, but for a row that a request holds locked, which the job leaves for its next run, so it never waits for a request (AUTH-047, DATA-20).
- A client meets an expired token's answer only until the job runs; either way, it signs in again.
- The job records, publishes and signals nothing: the re-check of the hub, which delivers events to each replica's streams, closed the session's streams once it stopped lasting (AUTH-047).

## Status

Accepted.
