# ADR-0141: A sign-in provider of each kind as the worked example

## Context

A fork signs in through the providers that its product needs, which the template can't know. A provider follows OpenID Connect, which defines how to read the user's identity, or OAuth 2.0 alone, which leaves that read to each provider. The template has to show a fork how to add a provider of either kind.

The alternatives lost:

- Two providers kept as the ones that the template stands for, which reads as a template tied to them.
- A neutral example alone, as the tests' stand-in provider is, which shows nothing of where a real provider departs from the standards.
- One provider that follows OpenID Connect, and none of OAuth 2.0 alone. Such providers are no exception, since Auth.js, a library of sign-in providers, declares 58 of its providers as OAuth 2.0 and 36 as OpenID Connect, and a fork that adds one would have no example of what such a provider does its own way, such as the read of the identity.

## Decision

The registry of providers does what every provider shares: reading its settings, the exchange of a code for an access token that RFC 6749 defines, and the read of the identity that OpenID Connect defines. A provider's file states where the provider is, and what it does differently (the auth spec's Signing in through a provider). The template keeps a provider of each kind as the worked example that a fork's own provider copies, and each is a part of the template, which a fork that doesn't need it leaves out, and is off until a deployment configures one of its clients (AUTH-081).

- Google follows OpenID Connect, so its file is a declaration, with the addresses it proves (AUTH-082). <!-- part: google -->
- GitHub follows OAuth 2.0 alone, so its file reads the identity its own way (AUTH-083). <!-- part: github -->

## Consequences

- A fork adds a provider by copying the example of its kind, and the guide to adding a module gives the steps.
- A provider that follows OpenID Connect needs little more than a declaration, since the registry holds the standards' code.
- The tests prove what every provider shares through the stand-in, so they hold in a fork that keeps no provider.

## Status

Accepted.
