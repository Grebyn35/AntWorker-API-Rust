# ADR-0140: A provider proves an address only where it is the address's authority

## Context

A sign-in through a provider gives the user's address, which the provider may mark verified, and ADR-0067 lets a provider that vouches for an address prove it in place of a code. But a provider that verified an address once, without being its authority, can't know whether the address still has the same owner: whoever holds the address later would reach the account through it.
Google says so of an address that it doesn't host. <!-- part: google -->

The alternative was to take every address that a provider marks verified.

## Decision

A provider proves an address only as the address's authority, which the provider's own behavior states. Any other address that a provider gives is a claim, as a typed one is, which, with email on, a code proves (AUTH-075). This refines the provider that vouches for an address of ADR-0067.

- Google proves an address that it marks verified, which ends in `@gmail.com` or belongs to a Google Workspace organization, which Google's documentation says its `email_verified` is authoritative for (AUTH-082). <!-- part: google -->
- GitHub proves none, since it claims authority over no address (AUTH-083). <!-- part: github -->
- A provider that the deployment names proves none, since the API can't know which addresses such a provider is the authority for (AUTH-103). <!-- part: openid_connect -->

## Consequences

- With email on, an account that registers through a provider that doesn't prove its address proves it with a code before the API serves it anything else (AUTH-025, AUTH-099).
- A provider's file states which addresses it proves, and a provider whose file states none proves none.
- With email off, an address that a provider doesn't prove is what its account claims (ADR-0067).

## Status

Accepted.
