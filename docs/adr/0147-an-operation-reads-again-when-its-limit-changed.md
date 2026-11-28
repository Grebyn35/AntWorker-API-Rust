# ADR-0147: An operation reads again once its wait changed which limit counts it

## Context

Which rate limit counts a request may depend on what its operation reads. A sign-in through a provider counts as a registration only when no account's provider identity holds its subject, the provider's ID for the user: a linked account's sign-in counts in no bucket of registrations, and a registration that sends its address a code counts in that address's bucket. The sign-in reads which account holds the subject without a lock, so once it holds the user's turn, the account it read may be gone, or hold the subject no more, and the sign-in registers after all. ARCH-11 has one unit of work for each operation, and among the reads that it allows before one, in a short transaction that writes nothing, is one of what decides which rate limit counts the request.

The alternatives lost:

- Registering uncounted, with which whoever removes an identity as they sign in through it sends its address a code that no limit counted.
- Counting every sign-in through a provider as a registration first, which would fill a linked account's bucket of registrations.
- Refusing the sign-in, for its client to send again, an answer that a client would handle for this race alone.

## Decision

A unit of work that finds, once it holds the lock it waited for, that what its operation read before it, to decide which rate limit counts the request, holds no more, ends with nothing written, and the operation counts in the limit that applies after all, and reads again in a new unit of work (ARCH-11). A sign-in through a provider that read a linked account, and finds it gone or without the subject, registers only after it has counted as a registration (AUTH-099).

## Consequences

- One unit of work writes and commits for each operation, and the read before it serves only the limit.
- No registration sends its address a code that no limit counted.
- The race costs the operation a second unit of work.
- A deletion of an account whose address changed while it waited reads again the same way, in the bucket of the address that the account holds then (AUTH-024).

## Status

Accepted.
