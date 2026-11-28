# ADR-0148: A workspace's transfer and deletion need a recent proof, under one code

## Context

A transfer hands a workspace, with all that its members share, to another account, and a deletion destroys it, each for good. With a session alone, whoever holds an owner's stolen session could do either, while a deletion of the account, which takes less with it, asks for the proof of ADR-0123. Requirement 7.5.3 of the Application Security Verification Standard (ASVS) asks for further authentication before highly sensitive operations at Level 3, past the bar of ADR-0063, as the proof of an export is (ADR-0137).

Each module that asks for the proof could also answer its absence with a code in its own namespace, `auth.reauthentication_required` with one of `workspaces` beside it. A client would tell them apart, though it answers each the same way: it asks for the proof, and sends the action again.

## Decision

- A transfer and a deletion of a workspace each need the proof of ADR-0123 of the session that authenticates them (WORKSPACES-018). The check follows the authorization, so a member who may not transfer or delete learns that first.
- Every action that needs that proof, in whichever module serves it, answers its absence with one code, 403 `request.reauthentication_required` (AUTH-023, ERR-02).

## Consequences

- A stolen session alone can't destroy or hand away what a workspace's members share.
- An owner proves who they are just before a transfer or a deletion.
- A client handles a missing proof once, whatever action asked for it.
- A superadmin's deletion of a workspace needs the same proof, and answers the same code without it (WORKSPACES-030). <!-- part: superadmins -->

## Status

Accepted.
