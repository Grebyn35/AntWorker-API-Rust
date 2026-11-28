# ADR-0125: What a deleted user made in a shared workspace stays with it

## Context

Deleting an account erases what every module keeps of the user (ADR-0031), and deletes each workspace whose only member they are (ADR-0016). In a workspace that they share with others, some rows are theirs in the sense that they made them, though the workspace holds them for its members, and the user's export leaves them out, since it holds the content of only the workspaces whose only member is the user (ADR-0040). Erasure could delete those rows with the account, or leave them to the workspace.

Deleting them lost: it would take away from the other members what the workspace holds.

## Decision

- What a deleted user made in a workspace they shared with others is the workspace's, and stays, without their ID; the workspace's log keeps each entry that named them, without their ID, their IP address and their user agent (ACCOUNTS-014, ADR-0124).
- A file they uploaded to such a workspace keeps its row, with its uploader null (ACCOUNTS-017). <!-- part: files -->
- An invitation they sent to such a workspace keeps its row, without its inviter, and an invitation addressed to their email stays as it was, the workspace's that sent it (ACCOUNTS-018). <!-- part: invitations -->
- The jobs enqueued for the user go with their account, those that their own operations enqueued among them (DATA-23).
- An invitation's email that their operation enqueued is among those jobs, so an invitee whose email wasn't sent before the deletion doesn't get it, though the invitation stays. <!-- part: invitations -->

## Consequences

- The other members keep what the workspace holds, without the deleted user's ID where a foreign key referenced them, which their deletion sets to null (DATA-05).
- No job enqueued for the user runs once they are gone (DATA-23), so an email that such a job would have sent is never sent.

## Status

Accepted.
