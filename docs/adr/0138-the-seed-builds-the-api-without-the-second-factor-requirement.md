# ADR-0138: The seed builds the API without the second-factor requirement

## Context

`seed` fills a development database with demo accounts and workspaces (ADR-0028), as a client of the API's own routes, but for what only an operator does. Its accounts register without an authenticator app, so on a deployment that requires a second factor of every user (ADR-0133), the routes that the seed sends as them would refuse them.

The alternatives lost:

- A seed that refuses while the setting is on, which makes a developer turn it off and on around every seed.
- A seed that sets an app up for each account and prints its secret, which needs the seed to compute the app's codes itself, since `system` depends on no other module and may not use `auth`'s (ARCH-05), and which makes every sign-in as a seeded account take an app's code.

## Decision

`seed` builds the API with `SECOND_FACTOR_REQUIRED` off, whatever the setting, so the routes that it sends as its accounts serve them; with the setting on, each of its accounts that has no app sets one up at its first sign-in, as an account that registered before the deployment turned the setting on does (SYSTEM-007, AUTH-070). The seed is a tool of development, which the API's guarantees don't reach.

## Consequences

- A developer seeds a deployment whatever its setting.
- A developer who signs in as a seeded account on a deployment with the setting on sets the account's app up first, as the account's answers say.

## Status

Accepted.
