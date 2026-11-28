# ADR-0143: The provider that the settings name must give tokens that lapse

## Context

The API keeps no provider's token, and a provider whose tokens don't lapse deletes each one once the identity is read (ADR-0139). For the OpenID Connect provider that a deployment names in its settings (ADR-0142), the API knows no way of the provider's to delete a token, and RFC 6749 only recommends that a token endpoint say when its tokens lapse (§5.1).

The alternatives lost:

- A setting for the provider's revocation endpoint (RFC 7009), through which the API would delete each token: one more setting, for an endpoint that a provider may not offer, and what a revocation takes back differs between providers, as Google's takes the user's consent.
- Taking any token and deleting none, which every provider that follows OpenID Connect allows, and which leaves a token that may not lapse at the provider after each sign-in.

## Decision

The provider that the settings name takes only an access token whose answer says that it lapses, by an `expires_in` above zero, and answers the sign-in of any other 503 `auth.provider_unavailable`, as it answers what the API can't read (AUTH-103, AUTH-077).

## Consequences

- A provider whose tokens don't lapse, or whose token endpoint doesn't say when they do, signs no one in, though its settings are accepted.
- A token that such a provider gave before the API refused it stays at the provider, held by no one.
- A sign-in that the API accepts leaves at the provider only a token whose answer said that it lapses.

## Status

Accepted.
