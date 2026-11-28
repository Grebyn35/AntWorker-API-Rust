# ADR-0132: Changing the email address takes a recent proof and a code of 80 bits

## Context

An account's address decides who reads its codes, and so who resets its password. A change of it has to prove the account's user, and that the new address is theirs. An address that a change asks for isn't any account's yet, so any number of accounts, each made for it, may ask to change to it, each with a code and a bucket of its own.

The alternatives lost:

- The current password in the request, rather than the one proof that every sensitive action takes (ADR-0123), which serves an account that signs in through a provider too.
- A code of 6 digits, as a verification code is: a count of each account's checks doesn't bound the guesses at an address that any number of accounts may ask for, and a count of the address across accounts would let anyone keep its owner from changing to it, as ADR-0129 says of a reset.
- A notice to the address before when a change is asked for, since nothing has changed then, and the email of the change tells the owner; a confirmation sent to the new address, whose owner has just entered its code and reads the answer; and the end of a pending change once the password changes, since a confirmation needs a session of the account's, and a change of the password ends every session but its own (AUTH-040).

## Decision

- Asking to change the address needs the session's proof of the last 5 minutes, by the password or through a provider, as requirement 7.5.1 of the Application Security Verification Standard (ASVS) asks (ADR-0123, AUTH-048).
- The new address is proved with a code of 16 characters of Crockford's base32 alphabet, 80 random bits, whose hash-based message authentication code (HMAC) covers the address, checked in the user's own bucket (AUTH-050, AUTH-051, AUTH-052).
- The HMAC of every code sent to an address covers that address, so none works once the account's address changes (AUTH-038).
- The address before, when the account had proved it, is told of the change, with the new address named (AUTH-053).
- An account that must still prove its address may change it, to correct one mistyped at registration.
- With email off, an address can't change: both routes answer 503 to a body that converts (AUTH-048, AUTH-052).

## Consequences

- 80 bits leave guessing hopeless whatever the number of accounts that ask, so no count of the address across accounts is kept, and no one keeps its owner from changing to it.
- A stolen session changes the address only with its user's proof, and the owner of a proved address learns of a change they didn't make.
- A change leaves the account's sessions, since ASVS doesn't count an address as a factor; its user ends them whenever they like (AUTH-045).

## Status

Accepted.
