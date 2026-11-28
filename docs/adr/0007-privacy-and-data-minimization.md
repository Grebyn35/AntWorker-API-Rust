# ADR-0007: Privacy and data minimization

## Context

Personal data reaches more places than the tables that own it: the payloads of events, audit entries, log lines and spans, the keys of rate-limit buckets, and what an answer to an unauthenticated request lets its sender infer. When each place follows its own convention, some leak. A lint that refuses fields by their names misses a field named otherwise, and an event that carries the details of a change gives them to every stream that receives it, whatever the permission checks of a read would withhold.

Whether an address has an account is personal data too. A sign-in or a password reset that answers differently for a known address tells anyone which addresses have accounts. A registration whose address an account holds, and a request to change one's address to one that an account holds, face the same question. The alternative there was to answer alike whether or not an account holds the address, and to tell the address's owner by email instead. That works only with email on, which a deployment may turn off (ADR-0067), and a registration answers with its new session (AUTH-001), which no answer for an address that an account holds can imitate.

## Decision

- An event's payload carries IDs and non-sensitive fields only, and clients fetch the details over REST, where the permission checks apply (API-19).
- Logs, spans and metric labels hold no personal data and no secrets. Redaction is by type: `EmailAddress` and `Secret` redact themselves when formatted, and a type that holds a client's IP address or user agent redacts its `Debug` or has none (OBS-04, SEC-01).
- Audit entries hold no plain personal data but an entry's IP address and user agent (SEC-18, ADR-0006).
- A rate-limit bucket's key is a keyed hash, so no bucket holds an IP address, an email or a user ID (PLATFORM-057).
- A failed sign-in gives the same answer, after the same hashing work, whether or not an account holds its address, and so do a password reset's request and the check of its code, as SEC-05 states, which also says what the time of a failure's record shows.
- Enumeration is accepted on registration and on the email-change pre-flight alone (SEC-05). A registration whose address an account holds answers 409 `auth.email_in_use` (AUTH-002), as a sign-in through a provider that would register does (AUTH-074, AUTH-076). A request to change one's address to one that an account holds answers the same (AUTH-048), once its session has proved its user within the last 5 minutes. Each is rate limited: registration by the IP limit, and with email on by a bucket of its address (SEC-13, AUTH-029), and the pre-flight by a bucket of the address asked for (AUTH-049).
- A client's telemetry reaches the collector through the API only for a user who consents, which the server checks (CLIENT_TELEMETRY-005). <!-- part: client_telemetry -->
- A public file's original name reaches only those who may read the file, and its public download names it by its ID (SEC-11). <!-- part: files -->

## Consequences

- A new type that holds personal data is written to redact itself, or without a `Debug`, whatever its fields are called.
- A client that shows an event's details reads them over REST, one request more for each event it shows.
- Anyone may learn whether an address has an account by registering with it, under the IP limit, and so may a signed-in user who has just proved who they are, by asking to change their address to it. The threat model records it, and TEST-02 tests every other pre-authentication path for its absence.
- A registration whose address an account holds says so at once, with email on or off.

## Status

Accepted.
