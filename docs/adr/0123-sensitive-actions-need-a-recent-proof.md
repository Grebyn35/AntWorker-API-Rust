# ADR-0123: A sensitive action needs a proof of the last 5 minutes

## Context

A session's tokens can be stolen, so an action whose harm a session alone shouldn't decide, the first being an account's deletion, needs proof that the person at the client is the session's user. The proof could ride in the action's own request, as the user's password, or a route of its own could check it and record it in the session for a short time.

The password in each action's request lost. An account's deletion is a `DELETE`, whose body HTTP gives no defined meaning (RFC 9110, §9.3.5). And it couldn't serve an account that signs in through a provider, or one with a second factor, whose proofs each take a round trip of their own.

## Decision

- A route of its own re-authenticates the request's session: with the password, and the second factor of an account that has one (AUTH-021, AUTH-065), or through a provider (AUTH-080). The proof sets the session's `authenticated_at`, as the start of a session and a change of the password through it do.
- A sensitive action needs its session's `authenticated_at` to lie within the last 5 minutes, by the database's clock, a fixed window; without it, the action answers 403 `request.reauthentication_required` and changes nothing (AUTH-023, ERR-02).
- Every check of a signed-in user's password, re-authentication's among them, counts in one bucket of the user's (AUTH-022, SEC-13).

## Consequences

- A thief who holds a session's tokens, but neither the password nor the user's account at a provider, takes no sensitive action.
- A client asks for the proof just before the action, and sends the action at once.
- A wrong password answers 403, not 401: the session still authenticates its requests, and a client that signs out on a 401 would end it.
- A stolen session gets 5 guesses at the password in 15 minutes, whatever it checks.
- Each later sensitive action takes this proof rather than one of its own, as an export does (ADR-0137), and as do a change of the email address (ADR-0132), ending another session (ADR-0130), a change of one's identities (ADR-0144) and a workspace's transfer and deletion (ADR-0148).

## Status

Accepted.
