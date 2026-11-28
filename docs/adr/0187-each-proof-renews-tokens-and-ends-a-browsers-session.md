# ADR-0187: Each proof renews a session's tokens, and a sign-in ends the browser's session

## Context

Requirement 7.2.4 of the Application Security Verification Standard (ASVS) asks for a new session token at each authentication, a re-authentication included, and for the end of the token before. A session's tokens stayed the same through a re-authentication and a change of the password, so whoever had copied them kept the session through its owner's change of the password. And a sign-in from a browser that already held a session left that session lasting, so on a shared browser the first person's session outlived the second person's sign-in.

The alternatives were:

- a new session at each proof, rather than new tokens for the same one, whose ID would change under its client's open streams;
- leaving the session that a browser holds until it expires, or ending it only when it is the same user's, either of which leaves the first user's session when a second signs in on a shared browser.

## Decision

- Each proof of who a session's user is, a re-authentication or a change of the password, gives the session a new pair of tokens, as a refresh does, and the answer delivers them (AUTH-095). A change of the password so answers 200 with the session and its tokens (AUTH-040).
- A request that starts a session from a browser that holds one ends the one it holds, in the same unit of work, whoever its user is (AUTH-096).

## Consequences

- Tokens that someone copied before a proof stop working at it, and a copied refresh token, once presented, ends the session (AUTH-012).
- A client replaces the pair it holds from the answer of a proof, as it does from a refresh's; one that loses the answer holds a pair that works no more, and signs in again.
- The session keeps its ID through a proof.
- On a shared browser, the next sign-in ends the session of whoever signed in there before.

## Status

Accepted.
