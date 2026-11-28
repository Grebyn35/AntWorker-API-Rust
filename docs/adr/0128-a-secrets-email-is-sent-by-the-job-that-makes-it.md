# ADR-0128: An email that holds a secret is sent by the job that makes the secret

## Context

An email that a change causes goes out through a job, after the change commits (ADR-0001): `Mail::send` enqueues the rendered email as the payload of a job, which delivers it at least once, with retries. A job's payload is a row, so an email enqueued that way stays in the table `jobs`, and in the write-ahead log and the backups, until it is sent. An email that holds a secret, the first being the code that proves an account's address, can't go that way: SEC-03 keeps such a code only as its hash-based message authentication code (HMAC).

The alternative was to enqueue such an email as any other, and narrow SEC-03 to let a code stay in a job's payload until its email is sent. It would have weakened a security guarantee for the sake of one way of sending.

## Decision

An email that holds a secret is sent at once, through `Mail::send_now`, by the module's own job that makes the secret, once that job has committed the secret's HMAC (platform spec, Sending email). The send's failure fails the job's attempt, and a retry makes a new secret, which the module's spec says replaces the committed one or sits beside it (ARCH-11, AUTH-030, AUTH-036, AUTH-050). Only a job's handler, and the tests of it, call `send_now`, so no request waits on the mail server.

## Consequences

- A request that asks for a code only enqueues a job, which holds no code, and no row holds a code but as its HMAC.
- Each attempt of such a job sends another email, with another secret and a new `Message-ID` (PLATFORM-025), so a receiving system can't recognize a second email as a repeat of the first, as it can an email that `Mail::send` enqueued.
- The job's send is work after its commit whose failure counts, one of the two kinds that ARCH-11 names, and its spec states what a second run causes (OPS-09).
- The seed, which reads the codes that its accounts' registrations send, can't read them from the queue, so it builds its `Mail` with an inbox in its own process, which receives what `send_now` sends.

## Status

Accepted.
