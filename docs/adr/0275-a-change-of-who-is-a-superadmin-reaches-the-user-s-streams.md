# ADR-0275: A change of who is a superadmin reaches the user's own streams

## Context

An operator's subcommand makes an account a superadmin, and ends its being one (ADR-0062). A client offers a superadmin's pages to a caller who reads `true` from `GET /v1/users/me/superadmin` (SUPERADMINS-006). The subcommand recorded its change in the account's own log, and published nothing, so a client that was open when the operator ran it went on showing what it had read, until it read again. After `superadmin add`, it offered no superadmin's page until then. After `superadmin remove`, it went on offering them, and a request of its user to a superadmin's route was refused, which the user's own log records (SUPERADMINS-004).

Other changes of a user's own reach their open clients through the stream, such as a sign-out on another device, which publishes `session.ended` to the user's streams (AUTH-046).

The alternatives were:

- **No event**, as before. A client reads the route when it starts, and when its stream has it load its state again (REALTIME-004), and reads it again once a superadmin's route refuses its user. A superadmin's route serves a caller only while they are a superadmin, whatever their client shows (SUPERADMINS-004); but a client that stays open needs a moment of its own to read again.
- **Closing the user's streams**, as a change of a membership does (SEC-06). The reason that such a stream gives, `access_changed`, tells of the caller's memberships (REALTIME-005), which the subcommand leaves as they are.
- **One event whose payload holds whether the user is a superadmin**, such as `{"superadmin": <boolean>}`. Each of the two changes has an audit action of its own, `superadmin.added` and `superadmin.removed`, and the events of a session and of an identity come in such pairs, each with the ID of what changed (AUTH-046, AUTH-089).

## Decision

- `superadmin add` publishes the user event `superadmin.added`, and `superadmin remove` publishes `superadmin.removed`, each to the streams of the user whose account it changed, with `{"user_id": <that user's ID>}`, in the unit of work that makes the change (SUPERADMINS-001, SUPERADMINS-003).
- A run of the subcommand that changes nothing publishes neither (SUPERADMINS-002, SUPERADMINS-003).
- The deletion of a superadmin's account publishes neither: the user's streams close with it, and their events go with the account (SUPERADMINS-007, ACCOUNTS-013).

The owner decided on 2026-12-04 that the two changes publish events. Their names, their payload, and that an account's deletion publishes none were decided as the developer's choice within it.

## Consequences

- The event reaches each open stream of the user once the change has committed, and its name tells a client which change it was, without a read.
- A client still reads `GET /v1/users/me/superadmin` when it starts, and when a stream's `stream.opened` says `"truncated": true` (REALTIME-004).
- Neither event's frame carries a trace ID, since no request published it (REALTIME-002).
- The seed's superadmin gets `superadmin.added` too, since the seed makes them one through the subcommand's operation (SYSTEM-010).
- The two events are additions to `/v1`, which a client that doesn't know them passes over (API-18).

## Status

Accepted.
