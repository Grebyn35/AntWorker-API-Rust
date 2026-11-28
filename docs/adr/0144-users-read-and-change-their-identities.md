# ADR-0144: A user reads and changes their identities on a recent proof

## Context

An identity is one way an account signs in: its password, or its account at a provider. A user needs to add a way in, such as a password to an account that signs in through a provider alone, to link a provider, and to remove either. Each change decides who signs in to the account, so a change made from a stolen session alone would add a way in of the thief's, or remove one of the owner's.

The alternatives lost:

- A password added and a provider unlinked on the session alone, and a password removed with the current password in the request, rather than on the one proof that every sensitive action takes (ADR-0123).
- Every other session ended when a password is removed, though nothing ties the sessions that signed in another way to it, and their user ends them whenever they like (AUTH-045).
- A link refused when the provider gives an address that another account holds, with which whoever registered with someone's address would keep its owner from linking their own account at the provider.
- A link that proves the account's address when the provider's matches it, which serves no account: with email on, an account reaches the route only once it has proved its address (AUTH-025).
- Changes that tell no one.

## Decision

- A user reads their identities (AUTH-085), and, once their session has proved who they are within the last 5 minutes (ADR-0123), as requirement 7.5.1 of the Application Security Verification Standard (ASVS) asks, adds a password to an account without one, links their account at a provider, and removes either, but the last (AUTH-086, AUTH-087, AUTH-088).
- A removal ends the user's other sessions that signed in with the identity (AUTH-088).
- A link looks at the provider's ID for the user alone, whatever address the provider gives (AUTH-087).
- Each change counts in one bucket of the user's (AUTH-090), and, with email on, tells the account's address (AUTH-091).

## Consequences

- A stolen session adds no way in, and removes none, without its user's proof.
- A user can't remove their last identity, so the API never lets them remove their only way back in (AUTH-088).
- A way in that someone else added survives its owner's reset, so the email of each change tells the owner to reset the password, which ends every session, and then to remove what they didn't add.
- The sessions that signed in another way stay when an identity goes, and their user ends them as they like (AUTH-045).

## Status

Accepted.
