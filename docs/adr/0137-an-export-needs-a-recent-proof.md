# ADR-0137: Requesting an export needs a proof of the last 5 minutes

## Context

An export's archive holds everything its user keeps (ADR-0031). A stolen session, which holds neither the password nor the authenticator app, would take it all in one request. Requirement 7.5.3 of the Application Security Verification Standard (ASVS) asks for further authentication before highly sensitive operations, at Level 3, past the bar of ADR-0063.

The alternative was to let any session request an export.

## Decision

Requesting an export needs the session to have proved who its user is within the last 5 minutes, the proof of ADR-0123; without it, the request answers 403 `request.reauthentication_required`, changes nothing, and doesn't count in the user's bucket of exports (ACCOUNTS-020, ACCOUNTS-021).

## Consequences

- A client asks for the proof just before it requests an export.
- The request reuses the check that a deletion of the account makes (AUTH-023), so it adds no mechanism.
- A stolen session alone can't have an export of the user's data built.
- The download of a ready export is a `user` route, which asks for no proof of its own (ACCOUNTS-026, the accounts spec's Routes).

## Status

Accepted.
