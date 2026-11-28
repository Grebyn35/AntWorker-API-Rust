# ADR-0079: A device token gives a known device a sign-in limit of its own

## Context

A password sign-in counts against the limits of its email, from each client address and from every address together (ADR-0078). Those two counts can't prevent a lockout alone: each address is bounded only by the IP limit, whose window holds attempts at many accounts, so a few addresses can keep the shared counts of many accounts full at once, window after window, and their owners then can't sign in with a password anywhere ([threat model](../operations/threat-model.md#sign-in-limits)). Counting per email and address alone would prevent the lockout, but would leave guessing one account from many addresses without a cap.

The alternative for the token itself was a signed token that carries its expiry and needs no table. Its expiry would be checked against the application's clock, which CODE-06 bans, or with a query of its own, where DATA-03 puts each expiry check in SQL against the database's clock.

## Decision

- A registration and each successful sign-in issue the device a device token for the account's address, a random token returned once and stored only as its hash, beside a hash-based message authentication code (HMAC) of its email, lasting `DEVICE_TOKEN_SECONDS` (AUTH-019).
- A sign-in that brings a token valid for its email counts only in that token's own limit, and in neither count of the email (AUTH-006), as the device cookies of the Open Worldwide Application Security Project (OWASP) do.
- A token is valid for one address of one account while the account holds it, and a successful sign-in with it ends it and issues the next ([auth spec](../spec/auth.md#device-tokens)).

## Consequences

- No attempt from elsewhere fills a known device's limit, so the owner signs in on each device that signed in within the token's lifetime and kept its token, whatever an attack does to the email's counts.
- An attacker with enough addresses still keeps a new device, or one whose token expired, waiting for a window that the attack leaves.
- A stolen token gives its thief that token's own limit, and still needs the password, until the owner's next sign-in on the device ends it.
- The tokens are rows, so their expiry is checked in SQL against the database's clock, and a change of the account's address deletes them (AUTH-019).

## Status

Accepted.
