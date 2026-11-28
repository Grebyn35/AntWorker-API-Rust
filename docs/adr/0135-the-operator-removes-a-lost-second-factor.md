# ADR-0135: The operator removes a lost second factor

## Context

A user who has lost their authenticator app and their recovery codes can't sign in on their own (ADR-0134). Requirement 6.4.4 of the Application Security Verification Standard (ASVS) asks that recovering from a lost factor take proof as strong as its setup did, and the setup needed a session and its user proved, by the password or a provider.

The alternative was a removal that the password and a code sent to the address start, after a wait that a signed-in device may cancel. Whoever knows the password and reads the mailbox would get through it, since ASVS doesn't count an email as a factor (6.3.6).

## Decision

The operator removes the user's app with the binary's subcommand `remove-second-factor`, on the deployment's server, once they have checked, their own way, that the person owns the account. The removal also removes the recovery codes, ends every session of the user, records `second_factor.removed` in the account's log, and, with email on, tells the address (AUTH-072). No route removes a factor on the proof of the address.

## Consequences

- Recovery depends on an operator, and on how they check who a person is, which the API leaves to them.
- Whoever holds the password and the mailbox alone can't remove the factor.
- The removal ends every session, since a lost phone may hold one.
- A user whose account someone else gave an app, from a stolen session and a proof of its user, is told so, with email on, by an email that tells them to ask the operator to remove it (AUTH-068, the auth spec's Second factors).

## Status

Accepted.
