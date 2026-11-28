# ADR-0026: Secrets and the security baseline

## Context

The API holds accounts, sessions and the data of workspaces, takes its secrets from its deployment, calls third parties, and is forked by teams that inherit its defaults. Without a stated bar, each module chooses its own protections, and nothing tells a reviewer, or a fork's auditor, what the API must meet. The gaps that such a bar closes are of a few kinds: a container that receives every secret of the deployment, hashes of secrets compared in a time that depends on their bytes, a fetch of a third party's URL that follows any redirect, responses without the headers that make browsers defend them, and no threat model or disclosure policy.

The alternative was to secure each feature as it was built, against no named standard. It costs less at first, but leaves no list to check the API against, and a fork can't tell what it inherits.

## Decision

- The bar is Level 2 of version 5.0.0 of the Application Security Verification Standard (ASVS) of the Open Worldwide Application Security Project (OWASP), but for the requirements that it leaves out, which the threat model lists, each with why and the controls that stand in for it, as [the security rules](../standards/security.md) say. `docs/operations/asvs.md` maps each requirement of the bar to the rules and behaviors that meet it.
- A secret arrives in an environment variable, or in a file that `<NAME>_FILE` names, and is held in a type that never prints it (SEC-01).
- Passwords are hashed with Argon2id, in the string format of the Password Hashing Competition (PHC), and rehashed when a successful sign-in finds one stored with older parameters (SEC-04). Tokens and codes come from the operating system's secure random source, are stored as hashes, and are compared in constant time (SEC-03, ADR-0032).
- Outbound HTTP goes through one of two clients, and the one for a third party's URL blocks private and loopback addresses and checks every redirect again (SEC-10).
- The API sets its security headers on every response that its router answers, and the proxy in front of it terminates TLS and sets HTTP Strict Transport Security (HSTS) (SEC-12).
- The threat model maps each threat to the rules that mitigate it, and `SECURITY.md` says how to report a vulnerability (SEC-17).

## Consequences

- The API is checked against a published list, requirement by requirement, and a fork inherits the map and the threat model, to extend with its own modules.
- A module uses the mechanisms that these rules name for its secrets, its outbound requests and its responses, rather than protections of its own.
- A requirement that the design leaves out is recorded with its reason and the controls that stand in for it, rather than left unmet without a word.
- The bar binds every module, so a feature that a small product could ship with less costs the controls that Level 2 asks.

## Status

Accepted.
