# ADR-0130: Ending another session needs a proof of the last 5 minutes

## Context

A user ends a session they don't recognize, such as one on a lost device, or every session but the one they are using. With the session alone as proof, a thief who holds one session could sign its owner out everywhere and keep their own. Requirement 7.5.2 of the Application Security Verification Standard (ASVS) asks for a factor proved again before a user ends their sessions, at Level 2, the bar that ADR-0063 sets.

The alternative was the session alone, with no proof beyond it.

## Decision

Ending another of one's sessions, or every other, needs the request's session to have proved who its user is within the last 5 minutes, the proof of ADR-0123; without it, the request answers 403 `request.reauthentication_required` and changes nothing (AUTH-044, AUTH-045). Ending the request's own session is signing out, which needs nothing more, as requirement 7.4.4 asks (AUTH-044).

## Consequences

- A stolen session can't end its owner's sessions, but the owner, who can give the proof, ends the thief's.
- A client asks for the proof before it ends another session, which costs its user a password, or a provider's sign-in, and a second factor's code where the account has one.
- Without the proof, the route answers 403 whatever session its ID names but the request's own, so the check comes before the session is read.

## Status

Accepted.
