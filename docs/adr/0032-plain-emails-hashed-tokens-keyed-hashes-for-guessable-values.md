# ADR-0032: Plain emails, hashed tokens, and keyed hashes for guessable values

## Context

The database holds values that a leaked copy of it must not give away: the tokens and the verification codes that act for a user, the emails and the IP addresses by which rate limits count requests, and the emails that audit entries name. A hash can stand in for each, but which hash depends on whether the value can be guessed. A token of 256 random bits can't be found from its SHA-256, while a code of six digits, or an email, is found by hashing every candidate. Emails also serve each sign-in's lookup, must be unique, and are stored to send mail.

The alternative was to store each email as a keyed hash too, beside its address, for lookups and uniqueness. It would protect nothing while the address itself is stored to send mail, and every lookup would need the key.

## Decision

- An email is stored as its normalized address, and a unique index keeps two users from holding one (ACCOUNTS-002, ACCOUNTS-004).
- A token is 256 random bits, stored only as its SHA-256 hash (SEC-03).
- A value short or common enough to guess is stored as a hash-based message authentication code (HMAC) with SHA-256, under `HMAC_KEY`, such as a verification code (SEC-03), a rate limit's key (DATA-23), the email that a device token was issued for (AUTH-019) and an email in an audit entry (SEC-18).
- Every comparison that involves a secret takes constant time (SEC-03).

## Consequences

- A copy of the database reveals no usable token or code, and timing reveals nothing (SEC-03).
- An email reaches lookups, the unique index and the mail server as it is, with no key involved.
- Replacing `HMAC_KEY` ends what the old key made: an outstanding code stops working, a device token stops counting for its email, and the rate limits' counts start afresh ([deploy.md](../operations/deploy.md#the-keys-that-a-deploy-generates)). A code expires within minutes anyway.

## Status

Accepted.
