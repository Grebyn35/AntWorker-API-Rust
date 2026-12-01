# ADR-0269: A transfer makes any other member the owner

## Context

A transfer made an admin of a workspace its owner, and its owner an admin, and refused a member who wasn't an admin, with 422 `workspaces.transfer_requires_admin` (ADR-0002, ADR-0016). The same owner makes a member an admin with one request, which needs no proof of who they are, where a transfer needs one (WORKSPACES-018). So the rule protected nothing: it cost a client two requests, which can stop halfway with a member left an admin, and it cost the API an error code. No reason for it is on record: the first specs stated it as a transfer that swaps the owner's role and an admin's, and the API that this one rewrites transferred to any member.

Products that hand a workspace or a team over reach any member, as each one's own page read on 2026-11-29: Slack's owner transfers ownership "to another member", Figma's "to any existing team member", and GitLab gives "a different member the Owner role". Stripe, the exception found, hands an account over only to an administrator.

The alternative was keeping the rule, which costs nothing to build: a client makes the member an admin first.

This changes one point of ADR-0002 and of ADR-0016, whom a transfer reaches, which each said was an admin. The rest of each decision holds, the fixed roles of the first and the lifecycle of accounts and workspaces of the second, so neither is superseded.

## Decision

A transfer makes another member of the workspace, whatever their role, its owner, and the owner before an admin (SEC-09, WORKSPACES-015). A transfer to the member who owns the workspace, its caller, answers 422 `workspaces.already_owner` (WORKSPACES-016).

The owner decided the guarantee on 2026-11-29.

## Consequences

- A client hands a workspace over with one request, to whichever member is to own it.
- The two roles no longer swap: the owner before becomes an admin whatever role the new owner held, so a workspace whose owner hands it to a member has an admin it didn't have.
- An owner who leaves a workspace, or deletes an account while they own a workspace that another member shares, first transfers it to any of its members, or deletes it (WORKSPACES-014, ACCOUNTS-012).
- `workspaces.transfer_requires_admin` is gone, and a transfer to its own caller answers another code. No final release has fixed the contract yet, so the change breaks no client that one served (API-18).

## Status

Proposed.
