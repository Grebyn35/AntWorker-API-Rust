# ADR-0078: Sign-ins count per email from each address and from all

## Context

A password sign-in passes the IP limit, then limits of its own, which count every attempt before the account is read (SEC-13). Requirement 6.1.1 of the Application Security Verification Standard (ASVS) asks how such limits defend against credential stuffing and guessing, and how they keep an attacker from locking an account's owner out. A limit per email alone fails the second: anyone who knows an address can send a few wrong passwords in each window and keep its owner from signing in with a password indefinitely.

The alternatives were:

- A limit per email alone, kept with its risk of lockout, below the bar that requirement 6.1.1 sets.
- A limit per email and client address alone, which leaves guessing one account from many addresses with no overall cap.

## Decision

A password sign-in counts against two limits of its email, beside the IP limit (AUTH-006, [threat model](../operations/threat-model.md#sign-in-limits)):

- the email from each client address, an IPv6 address counted by its /64 prefix, as the IP limit counts it, by default 5 attempts in each window of 15 minutes;
- the email from every address together, by default 50 in the same window, which counts only the attempts that the first limit lets through, so no one address fills it.

The numbers are settings, and startup refuses a limit from each address above half the limit from every address (AUTH-006). Beyond a limit, the sign-in answers 429 before it reads the account. A sign-in that brings a device token valid for its email counts in neither, only in that token's own limit (ADR-0079).

## Consequences

- One address fills only its own count, and the limit from each address, at most half the shared one, keeps any one address from filling the shared count. Guessing one account from many addresses is capped by the shared count.
- An attacker with enough addresses can still keep the shared counts of many accounts full, since the IP limit alone bounds each address. A device that signed in before escapes that through a device token, whose own limit no attempt from elsewhere fills (ADR-0079).
- A user who shares a client address with an attacker shares that address's count.

## Status

Accepted.
