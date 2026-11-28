# ADR-0036: The commit decides the outcome

## Context

A unit of work commits or rolls back as a whole (ADR-0001), but a response can still disagree with what committed. A step after the commit, such as sending an email, may fail, and answer an error for a change that committed, so that a client that retries repeats it. An operation that records a security failure, such as a sign-in with a wrong password, must commit that record and still answer with the failure, rather than roll the record back with the attempt.

The alternative was to answer from what the code did, whatever the commit recorded: a failure after the commit, or a failure that the operation found and recorded, would each answer as an error, and the client couldn't tell what committed.

## Decision

- Once a unit of work commits, the response reports what it recorded. A unit of work that recorded a security failure answers with that failure, such as 401 for a failed sign-in, and any other commit answers with success (ARCH-11, PLATFORM-008).
- Work after the commit happens through jobs and events, so it can't turn a committed change into an error, but for the two kinds that ARCH-11 names: a download's reads of the bytes it stored, and the send of an email that holds a secret its job made, whose failure fails that attempt of the job.

## Consequences

- A client acts on what the API recorded, since the response matches what committed.
- An effect that can fail after the commit, such as an email's delivery, runs as a job, which retries on its own rather than failing the request (ADR-0001).
- A failed sign-in's record commits beside the 401 that answers it (PLATFORM-008).
- A download whose bytes fail once its status is sent ends short of its length (PLATFORM-100), while its record of the download stays committed, and its client may ask again for the bytes it lacks (PLATFORM-081).

## Status

Accepted.
