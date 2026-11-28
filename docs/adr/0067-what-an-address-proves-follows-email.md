# ADR-0067: What an address proves follows whether email is on

## Context

Email is optional: a deployment may run without sending any (PLATFORM-022). An account's address is what its owner typed or what a provider named, and only a code sent to the address, or a provider that vouches for it, proves that the account's owner holds it. Without a proof, anyone can register an address that isn't theirs and appear under it in member lists and audit entries, and whoever holds the address, taking the account back through a password reset, inherits what it built. With email off, no code can reach an address, so an account can prove it only through a provider.

The alternatives were:

- A proof required whatever the deployment, which would make email required where it is meant to be optional.
- A proof required for invitations alone, which would make email required wherever invitations are, and would give an invitee no reason to verify, so they would miss their invitations without knowing why. <!-- part: invitations -->
- A setting of its own for the proof. Once email on means the proof, the setting adds only email on with addresses unproved, and whether a product serves an account before it verifies is the product's choice, made in its code.
- A check left to the client, which any other caller skips: a route treats every caller the same, whatever the client offers, and the security bar, Level 2 of the Application Security Verification Standard (ASVS), asks that access rules be enforced on the server.

## Decision

- With email on, an account proves its address, by a code sent to it or through a provider that is the address's authority, before the API serves it anything but what verifying needs (AUTH-025, AUTH-075). `platform::authn` makes the check as each request is authenticated, so every route a fork adds is covered without a check of its own.
- Every answer that holds a session says whether its account must still verify (AUTH-026).
- With email off, nothing asks for a proof and no request is refused for it, so an address that no provider proved is what its account claims.
An invitation reaches whichever account holds its address. <!-- part: invitations -->

## Consequences

- A deployment with email off serves its accounts without a proof, and its addresses are claims.
- With email on, an account that hasn't proved its address is refused with `request.email_unverified` on each route that authenticates it but those of verifying, and a client learns from the session that it must show the code's screen first.
- A deployment that turns email on later has every account whose address no provider proved prove it as a new account does.

## Status

Accepted.
