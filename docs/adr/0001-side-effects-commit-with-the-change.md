# ADR-0001: Side effects commit atomically with the change

## Context

A change that a request makes has effects beside its own rows: the audit entries that record it, the events that tell clients of it, and the work it leaves for later, such as an email. When those effects are written or sent outside the change's transaction, two kinds of fault follow: a change commits without its effects, or an effect goes out for a change that rolled back. A third follows when a step after the commit fails: the client is told of an error for a change that committed.

The alternative was to write audit entries in the transaction and to send events and email at their best effort after it. It is simpler, but it keeps two of the three faults.

## Decision

A transactional outbox. Every operation that changes state runs in one unit of work, one database transaction, which writes its audit entries, its events and its jobs beside its change (DATA-22, ARCH-11). After the commit, a dispatcher delivers each job at least once, with retry and backoff, and every job's handler is idempotent, but for an effect outside the API that a run can't take back, such as an email's delivery, whose repeat its spec states (OPS-09). No transaction waits on another system: an external effect that follows a change is a job (DATA-21). The commit decides the response, as ADR-0036 records with the two kinds of work after it that ARCH-11 names.
An upload writes its object before the transaction that writes its row, and periodic jobs delete each object that no row names. <!-- part: files -->

## Consequences

- An audit log, a stream of events and the email that a change sends agree with what committed.
- A job may run twice, so a job's handler is written to repeat safely, or its spec says what a repeat causes.
- What a change causes elsewhere happens after its commit, a moment later, never inside the request.
- Postgres holds the audit entries, the job queue and the event log beside the changes they follow, so no second store has to agree with it (OPS-08).

## Status

Accepted.
