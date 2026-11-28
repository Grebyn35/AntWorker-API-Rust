# ADR-0139: The API keeps no OAuth provider's token

## Context

A sign-in through an OAuth provider exchanges a code for an access token, with which the API reads the user's identity. The API could store each token, encrypted, for each session, and revoke it when the session ends. But no request needs a provider's token once the identity is read, and a stored token would be a credential of another system to guard.
Google's access token lapses about an hour after its sign-in, so a revocation later revokes nothing, and revoking it also takes back the user's consent, which Google then asks for again at their next sign-in. <!-- part: google -->

## Decision

The API keeps no provider's token: the access token that a sign-in's exchange gets reads the identity once, and is kept in no row, no log and no answer, and no refresh token is asked for. A provider whose tokens don't lapse deletes its token once the exchange ends, unless its own behavior takes only a token that says it lapses (AUTH-079).

- Google's token lapses on its own, and isn't revoked (AUTH-082). <!-- part: google -->
- GitHub's, which doesn't lapse, is deleted through GitHub's API at once, which keeps the user's grant (AUTH-083). <!-- part: github -->
- The provider that the deployment names takes only a token that lapses (ADR-0143). <!-- part: openid_connect -->

## Consequences

- A copy of the database or of a backup holds no provider's token.
- The API learns nothing from a provider after a sign-in, so a sign-out there, an account that the provider closed or a consent that its user withdrew ends no session of the API's.
- A deletion that fails, or doesn't end in time, is logged and counted, and refuses nothing (AUTH-079).
- Nothing that the API does later acts at a provider for its user.

## Status

Accepted.
