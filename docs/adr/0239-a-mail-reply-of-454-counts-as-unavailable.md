# ADR-0239: A mail server's reply of 454 counts as unavailable

## Context

`platform.mail_sends` counts each send of an email by how it ended, `sent`, `refused` or `unavailable`, and the alert MailServerUnreachable pages on sends that end `unavailable` while none is taken or refused (PLATFORM-105, OBS-14), long before the emails' retries end in dead letters. A server that answers the Simple Mail Transfer Protocol (SMTP) command `STARTTLS` with 454 says that TLS isn't available for now (RFC 3207), and takes no email while the deployment asks for `STARTTLS`. The count read every reply from 400 to 599 but 421 as `refused`, so such a server paged no one, and the dead letters' ticket, JobsDeadLettered, reported it hours later.

Two alternatives lost. Documents that followed the code would have left such a server paging no one. A transport that opened its own connections could have told a reply to `STARTTLS` from a reply to another command, which the mail library's errors don't name.

## Decision

A reply of 454 counts as `unavailable`, as a reply of 421 does, whichever command it answers, and each other reply from 400 to 599, a 5xx to `STARTTLS` among them, counts as `refused` (PLATFORM-105). The platform spec's Design of sending email and the runbook of MailServerUnreachable say the same. The count decides nothing of a send's retries.

## Consequences

- A server that refuses `STARTTLS` for now pages as one that doesn't answer does.
- The count reads the reply's code alone, so a 454 that answers another command, such as `AUTH` or `RCPT`, counts as `unavailable` too.
- A 5xx to `STARTTLS` counts as `refused`, so a server that refuses TLS for good raises no MailServerUnreachable. Such a failure ends its email in a dead letter at once (PLATFORM-021), which JobsDeadLettered reports.

## Status

Accepted.
