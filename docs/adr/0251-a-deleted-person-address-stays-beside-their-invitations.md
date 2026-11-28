# ADR-0251: A deleted person's address stays in what their invitations left

## Context

Deleting an account deletes everything the account holds, so that no row holds the user's email afterwards, but for what the accounts spec lists (ACCOUNTS-013). An invitation addressed to a person's email is the workspace's, and stays when that person's account is deleted (ADR-0125, ACCOUNTS-018). What inviting them left beside the invitation holds their address too, and each of those is another user's or the workspace's: the answer that the inviter's idempotency record keeps, the job of the invitation's email or its dead letter, and another user's export that holds the invitation.

The alternative was a deletion that searched the jobs' payloads and other users' exports for the address, while the invitation itself, which the workspace keeps, holds it anyway.

## Decision

After a person's account is deleted, their email address stays in what an invitation to them left beside the invitation, each for its own time (ACCOUNTS-013, the accounts spec's Design of deleting an account):
- the answer that the inviter's idempotency record keeps, until the hourly sweep deletes the record once it is 24 hours old (PLATFORM-019);
- the job of the invitation's email, until the email is sent, or, should it fail, for as long as its dead letter keeps its payload (PLATFORM-014);
- another user's export that holds the invitation, until the export expires and the hourly job deletes it (ACCOUNTS-022, ACCOUNTS-027).

## Consequences

- A deletion doesn't search other users' jobs, records or exports for the address.
- Each place where the address stays keeps it for a bounded time, a dead letter's retention the longest (PLATFORM-014).
- An invitation's email that a job holds may still be sent to the address after the deletion.

## Status

Accepted.
