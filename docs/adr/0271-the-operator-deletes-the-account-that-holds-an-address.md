# ADR-0271: The operator deletes the account that holds an address

## Context

A user deletes their own account, once their session has proved them within the last 5 minutes (AUTH-023, ADR-0016), and nothing else deleted one. Someone who can't sign in, or who never took an account that holds their address, can only ask the deployment to erase what it holds of them, and the General Data Protection Regulation asks the controller to answer that request (Article 17(1)). The operator's only way to answer it was SQL by hand, which skips what a deletion does across the modules: each one's personal data, the sessions and their streams, the workspaces whose only member the user is.
With email on, the setup subcommand creates the owner's account when no account holds the owner's address (WORKSPACES-024), and an account that nobody takes, since nobody reads the email, or since its owner refuses the terms of service (ADR-0268), stays, with the workspace set up for it. <!-- part: workspace_setup -->

The template already trusts the operator with the account that holds an address: `remove-second-factor` (ADR-0135) and `end-sessions` (AUTH-094) each act on one, on the deployment's server, the first once the operator has checked, their own way, that the person who asks owns it. The operator holds the database too, its password and its backups, so a subcommand gives them no power that they lack.

The alternatives were:

- **Nothing.** An operator answers an erasure request by hand, in SQL.
- **A subcommand that deletes only an account that has no identity**, which nobody ever took. It bypasses no user's proof, but answers no erasure request of a user who signed in, and the operator's other subcommands act on the account that an address names, not on a condition.
- **A route of a deployment's administrators that deletes an account.** It would put the deletion behind a session, which a stolen token holds, where a subcommand needs the server, and it would serve only the forks that have such administrators.

## Decision

The binary's subcommand `delete-account`, given an address, deletes the account that holds it, whatever it is, through the deletion that a user's own deletion runs, with the workspaces whose only member the user is (ACCOUNTS-039). It runs in two steps, since only a restore of the whole database undoes it: given the address alone, it changes nothing and shows the operator the user's ID, the account's name, when it was created, how many workspaces would go with it, and how many workspaces that another member owns the user would leave (ACCOUNTS-040); given `--confirm` too, it deletes. It refuses while the user owns a workspace that has another member, as the user's own deletion does (ACCOUNTS-012, ACCOUNTS-041). It logs the user's ID and never the address, and, with email on, tells the address that the deployment's operator deleted the account (ACCOUNTS-015). It is core, since every fork answers erasure requests.

The owner decided it on 2026-12-01, as the option that deletes any account by its address.

## Consequences

- An operator answers a request to erase an account without SQL, and the deletion erases what the user's own would.
- An account that the setup subcommand created for an owner who never took it goes the same way. <!-- part: workspace_setup -->
- Whoever talks the operator into deleting someone else's account deletes it: the operator checks that the person who asks owns the address, as for `remove-second-factor`. With email on, the address is told, so an owner who didn't ask learns of it.
- The deletion runs for an `Erasure` that `platform::authn` builds from the user's ID, where the user's own builds it from their `Principal`: the entry `member.left` of a workspace that the user leaves records no actor, since the user didn't act.
- The subcommand's log, which names the user by their ID, records that the operator deleted the account, whose own log goes with it.
- An account whose user owns a workspace with another member stays until the workspace has another owner, or no other member.
- Its email counts in no bucket: the per-action limits are those of a route's actions (SEC-13), and the subcommand runs only on the server, as `remove-second-factor` does.

## Status

Proposed.
