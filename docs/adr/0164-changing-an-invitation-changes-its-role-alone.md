# ADR-0164: Changing an invitation changes its role alone

## Context

An invitation offers a role in a workspace to an email address, and expires `INVITATION_EXPIRY_DAYS` after it was sent (INVITATIONS-001). A workspace's owner and its admins may change its invitations, and the question was what a change may change: its role, its expiry, or both.

Two alternatives lost:

- A change of the expiry to any later moment, which would let an invitation outlive the deployment's setting without bound.
- A change of the expiry bounded by that setting. It keeps shortening an invitation, and lengthening it without an email, at the cost of a request field that holds a moment, which a client writes, and of a merge patch whose members are all optional (ADR-0151).

## Decision

- Changing an invitation, `PATCH .../invitations/{invitation_id}`, takes the merge patch `{"role": <role>}`, as a member's change of role does, and stores the role; its inviter and its expiry stay, and no email is sent (INVITATIONS-013).
- An invitation's expiry moves only when the invitation is sent again (INVITATIONS-015) or its address is invited again (INVITATIONS-003): each gives it the full `INVITATION_EXPIRY_DAYS` from then, and enqueues its email again.

## Consequences

- An invitation's expiry is always the one that it was given when it was last sent.
- An invitation lives longer only by being sent again, which enqueues its email, and which counts in the limit on invitations (INVITATIONS-009).
- A client writes no moment for an invitation: the deployment's setting decides each expiry.

## Status

Accepted.
