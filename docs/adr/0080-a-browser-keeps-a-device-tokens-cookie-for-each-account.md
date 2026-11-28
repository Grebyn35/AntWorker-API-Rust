# ADR-0080: A browser keeps a device token's cookie for each account

## Context

A browser receives its tokens as cookies rather than in a body (AUTH-015), and that includes the device token that a registration or a sign-in issues (ADR-0079). One browser may sign in to several accounts, and each account's device token has to survive the others' sign-ins: a device token is valid for one address of one account (AUTH-019), and a sign-in from a browser that holds none for the account counts in the email's limits, which an attack can fill.

The alternatives were:

- One cookie that each sign-in overwrites. A sign-in to another account left the first account's owner without a token on that browser.
- One cookie that lists every account's token. It would need a cap and an order in which to drop tokens, and could give no token an expiry of its own, since a cookie has a single expiry.

## Decision

A browser keeps each account's device token in a cookie of its own, `__Host-device_token_` followed by 16 hexadecimal digits of a keyed hash of the email, which a sign-in of that email reads when its body holds none (AUTH-015, AUTH-019). The name shows neither the email nor the hash that the tokens' table stores ([auth spec](../spec/auth.md#device-tokens)).

## Consequences

- A browser holds a token for each account it signs in to, so each account's owner keeps their own limit there whatever other accounts sign in.
- Each cookie expires with its token.
- The sign-in computes the cookie's name from the email it is given, and reads that cookie alone of those that the browser sends.

## Status

Accepted.
