# ADR-0136: A reset of an account with an authenticator app needs the app

## Context

A password reset proves only that its requester reads the account's mailbox (ADR-0129). For an account with an authenticator app, the app still keeps out whoever resets the password without it, since a reset starts no session and the next sign-in asks for the app. But that person would have set a password that the account's owner doesn't know, which keeps the owner out until a reset of their own.

The alternative was the emailed code alone, which left the factor to the next sign-in: the account stayed safe, but its owner lost their password.

## Decision

A reset of an account with an authenticator app needs, beside the code sent to the address, the app's code or a recovery code. Without either, or with one that isn't the account's, the reset sets no password and leaves the account's reset codes as they were (AUTH-098).

## Consequences

- Whoever reads the mailbox alone resets nothing.
- A user who lost the app resets with a recovery code, or once the operator has removed the app (ADR-0135).
- A reset's check of the factor counts in the user's bucket of completions of a sign-in, so a reset gives a guesser no bucket of its own (AUTH-098, AUTH-061).

## Status

Accepted.
