# ADR-0016: Account and workspace lifecycle, with immediate deletion

## Context

A user who deletes their account may own workspaces that others work in. Deleting those workspaces with the account takes the other members' data with it, and leaving them without an owner breaks the rule that every workspace has exactly one (ADR-0002). A transfer has to leave the former owner somewhere, and a registration has to decide whether it creates a workspace for the product's shape to fill.

How a deletion happens is a choice of its own. A grace period keeps a deleted account for some days, from which its user can restore it, which protects against a mistaken deletion, and against one made through a stolen session. It was considered and not taken. It keeps the data that its user asked to have erased, needs a state between an account that serves and one that is gone, which every module and every check of a session has to honor, and a job that ends the deletion later, and it makes the email that tells the user their data is deleted untrue until then. Rows are deleted, not flagged (DATA-06), and a grace period would be the one exception.

## Decision

- A deletion of an account is refused while its user owns a workspace that has another member, and the user transfers or deletes such a workspace first (ACCOUNTS-012, ACCESS-008). A workspace whose only member is the user is deleted with the account (ACCOUNTS-013).
- The deletion is immediate, with no grace period. One unit of work deletes the user's record and everything their account holds, and, in each workspace they share, ends their membership, while what they made there stays the workspace's, without their ID (ACCOUNTS-013, ACCOUNTS-014).
- A deletion needs a session that proved its user within the last 5 minutes (AUTH-023), counts in a bucket of the account's email (AUTH-024), and, with email on, sends the address an email that says the account and its data are deleted (ACCOUNTS-015).
- Registration creates no workspace (`docs/architecture.md` §5): a workspace comes from the parts of the template that a fork keeps.
- A transfer makes an admin the owner, and the former owner an admin (SEC-09, WORKSPACES-015).
- Accepting an invitation while already a member answers 409 and changes nothing (INVITATIONS-006). <!-- part: invitations -->

## Consequences

- No member loses a workspace because its owner deleted their account, and every workspace keeps one owner.
- No route undoes a deletion: once it commits, no row names the user but those that ACCOUNTS-013 lists.
- What stands against a mistaken or a stolen deletion comes before it, the recent proof and the rate limit, and, with email on, the email after it tells the address's owner.
- An owner who deletes their account, or leaves a workspace they share, first transfers it to an admin, making a member one where none is, or deletes it.

## Status

Accepted.
