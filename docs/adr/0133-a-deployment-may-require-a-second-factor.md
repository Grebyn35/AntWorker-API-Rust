# ADR-0133: A deployment may require a second factor of every user

## Context

The security bar is Level 2 of the Application Security Verification Standard (ASVS), but for the requirements that the security rules leave out, among them 6.3.3, which asks for a second factor of every user: every user may add one, so that a product's users can sign in without setting one up (ADR-0063). Some products need the requirement in full, and something has to require the factor of their users.

The alternative was to let a workspace's owner require one of its members, as a GitHub organization can, which would add a setting that owners manage, and a check of the member's factor to every workspace request.
Another was to keep the requirement to superadmins alone, as ADR-0063 left it. <!-- part: superadmins -->

## Decision

A deployment may require a second factor of every user through the setting `SECOND_FACTOR_REQUIRED`, `false` by default. While it is on, an account without an authenticator app is refused every request but those that setting one up needs and those that verifying an address needs, with 403 `request.second_factor_setup_required` (AUTH-070), and its user can replace their app but not remove it (AUTH-071). A fork so meets requirement 6.3.3 in full through its configuration.

## Consequences

- `platform::authn` refuses such an account as it builds the `Principal`, so a route that a fork adds is covered without a check of its own.
- The verifier reads whether an account has an app only while the setting is on, so a deployment without it pays nothing for it.
- Every answer that holds a session says whether its account must set an app up, so a client shows the setup first (AUTH-070).
- No setting requires a factor of one workspace's members alone.
- The operator's removal of a lost app removes it whatever the setting (AUTH-072, ADR-0135).

## Status

Accepted.
