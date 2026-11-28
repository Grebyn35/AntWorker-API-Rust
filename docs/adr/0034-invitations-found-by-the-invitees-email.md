# ADR-0034: Invitations found by the invitee's email, accepted in one unit of work

## Context

An invitation offers a role in a workspace to an email address, which may belong to no account yet, or to an account that belongs to no workspace. The invitee must find their invitations without being a member of the workspaces that sent them, in every workspace at once, and accepting must not leave a membership whose invitation stays, or an invitation deleted with no membership. An invitee who is signed in should learn of a new invitation without asking again.

The alternative for the names on the list was to store the workspace's and the inviter's names with the invitation, as they stood when it was sent. The list would then show names that their owners have changed since, and the name of an inviter whose account is gone.

## Decision

- An invitation is addressed to an email, and reaches whichever account holds the address when the invitee lists or accepts it ([invitations spec](../spec/invitations.md#who-an-invitation-reaches)).
- `GET /v1/users/me/invitations` lists the caller's unexpired invitations in every workspace, found by their own email, with the workspace's and the inviter's names read from those modules for the page as it is read, and works while the caller belongs to no workspace (INVITATIONS-004).
- Accepting adds the caller to the workspace with the invitation's role, and deletes the invitation, in one unit of work (INVITATIONS-005, INVITATIONS-006). Declining deletes it (INVITATIONS-017).
- When the invited email belongs to an account, a new or refreshed invitation publishes the user event `invitation.received` to that user (INVITATIONS-008).

## Consequences

- A user joins a workspace from an invitation whether or not their account existed when it was sent.
- With email on, only an account that proved the address sees its invitations; with email off, an address that no provider proved is only what its account claims ([invitations spec](../spec/invitations.md#who-an-invitation-reaches)).
- The list reads the names as they stand, and an inviter's as null once their account is deleted (INVITATIONS-004).
- An address that no account holds gets no event: the invitation email is what tells its person to sign in, or create an account, with that address (INVITATIONS-010).

## Status

Accepted.
