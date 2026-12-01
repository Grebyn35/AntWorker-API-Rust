# ADR-0270: A superadmin transfers a workspace to one of its members

## Context

Of a workspace's members, only its owner transfers it, deletes it, makes a member an admin or removes an admin (the access spec's matrix, SEC-09). The owner's account can't be deleted while the workspace has another member (ACCOUNTS-012), and no subcommand that an operator runs changes who owns a workspace. So a workspace whose owner left the organization it serves, or doesn't answer, kept that owner for good, unless a superadmin deleted it with everything in it (WORKSPACES-030), or someone edited the database by hand, past the audit log and the access-change signals.

A superadmin sees a workspace's content only as one of its members, and sees no member of it but its owner (ADR-0062), and no transfer makes a user a member without their consent (ADR-0159). A superadmin hands a workspace that they created over through the owner's transfer (ADR-0066), which reaches any of its members since ADR-0269, where ADR-0066 named an admin of it; the rest of ADR-0066 holds.

Hosted products, each read on its own page on 2026-11-29, differ. GitLab's steps for an instance's administrator are to "Give a different member the Owner role". Slack "may be able to help transfer the Primary Owner role" when its owner "is no longer available", on a request of "a senior staff member". Atlassian contacts the current admin, and transfers the role after three days without an answer. Stripe tells the owner by email and by a text message, and the owner can cancel the request before it is final. Trello changes no workspace's admins.

The alternatives were:

- **A subcommand that the operator runs on the server**, as the removal of a lost second factor is (ADR-0135). It would serve a fork without superadmins too, but where a deployment has superadmins, those who look after its workspaces may not reach its server, and it costs a task, a section of the deploy guide and an end-to-end test. A fork that needs one can add it.
- **A transfer to an admin only.** A workspace without an admin can't get one while its owner is gone, since only the owner gives that role.
- **A transfer to any account.** It would make a user a member without their consent, and would let a superadmin take any workspace for themselves.
- **A transfer that waits some days for the owner, who may cancel it.** It needs a pending transfer, a job that ends it and a route that cancels it, and an owner who is gone, whom the transfer serves, answers nothing.
- **A superadmin naming the new owner by their user's ID**, or reading a workspace's members to find it. A superadmin sees no member but the owner, and a request for help names a person by their address.

The transfer sends an email, so it has a per-action limit (SEC-13), and a count commits by itself, before the unit of work opens, since no request holds a pooled connection while it waits for a second (PLATFORM-011). The limit could count in the handler, which no route's does, or after an authorization in a transaction of its own that writes nothing, which would give the extractor a second way of authorizing, for one route; or the route could hand its service the extractor, as a workspace route with a per-action limit hands its service `Authorize<P>` (ARCH-09).

## Decision

A superadmin transfers any workspace to one of its members other than its owner, whatever their role, whom they name by the address of the member's account, through `POST /v1/superadmin/workspaces/{workspace_id}/transfer`: the member becomes the owner, and the owner before an admin, as in an owner's transfer (ADR-0269, WORKSPACES-032). It needs what their deletion of a workspace needs: an authenticator app, and a session that proved its user within the last 5 minutes (SUPERADMINS-005, ADR-0148). It counts in a bucket of the superadmin's, since it sends an email (SEC-13, WORKSPACES-035): its route hands the service `AuthorizeSuperadmin`, which the service opens once the count passes, so a caller who is no superadmin counts too, and their requests beyond the limit answer 429, before anything authorizes or records them, as any request refused before its authorization. It is recorded in the workspace's log, which the owner before reads as an admin, and in the superadmin's own, each as a superadmin's act, and, with email on, an email tells the owner before (WORKSPACES-034). A path that names no workspace, an address that no member holds and one that the owner's account holds are refused, and change nothing (WORKSPACES-033).

The owner decided the guarantee on 2026-11-29: a superadmin transfers any workspace, one that they don't own among them, to a member of it, whatever their role, and to nobody else. A superadmin who owns a workspace transfers it through their route as they would any other.

## Consequences

- A workspace whose owner is gone keeps its content and its members, without an edit of the database.
- A superadmin hands a workspace only to someone who has joined it, so to themselves only when they are a member.
- The owner before can't refuse the transfer: they learn of it from the workspace's log, and, with email on, from the email, unless a deletion of the superadmin's account takes the email's job with the superadmin's other jobs before it is sent (DATA-23).
- An answer tells a superadmin whether a member's account holds an address, which ADR-0062 doesn't give them otherwise: an address that no member holds changes nothing, and one that a member holds transfers the workspace, which both logs record.
- A fork without superadmins has the owner's transfer alone.

## Status

Accepted.
