# ADR-0142: A deployment may name an OpenID Connect provider in its settings

## Context

Some deployments sign their users in through a provider of their own, such as an organization's. A provider's addresses are constants in its file (ADR-0141), but such a provider's differ between deployments, which makes them settings (OPS-02). Left to each fork's code, every fork that needs one would write a provider's file for its deployment's addresses.

The addresses could also come from the provider's discovery document, which it serves under its issuer. But a read of it at startup would keep the API from starting while the provider is down, and the addresses would then come from a third party's document, not from configuration or the code, whose addresses alone SEC-10's configured client calls, such as a provider's endpoints.

## Decision

A deployment may name an OpenID Connect provider of its own in its settings, with no file of a fork's: one client, a name, an issuer, and the addresses of the provider's three endpoints (AUTH-084). Its subject, the provider's ID for the user, holds its issuer, so a sign-in under another issuer reaches no account of the first's users, and it proves no address (AUTH-103, ADR-0140).

## Consequences

- An operator sets such a provider up through the settings alone, and startup refuses an issuer or an address that isn't an `https` URL (AUTH-084, OPS-01).
- A provider that moves an endpoint needs its deployment's settings changed, since the API reads no discovery document.
- An account that registers through it proves its address with a code, with email on, since the provider proves none.
- It must give tokens that lapse (ADR-0143).

## Status

Accepted.
