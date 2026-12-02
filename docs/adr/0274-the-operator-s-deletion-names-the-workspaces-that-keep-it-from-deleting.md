# ADR-0274: The operator's deletion names the workspaces that keep it from deleting

## Context

ADR-0271 gave the operator `delete-account`, which refuses while the account's user owns a workspace that has another member, as the user's own deletion does (ACCOUNTS-012). This record changes one point of it: what that refusal tells the operator. The rest of ADR-0271 holds.

The refusal said how many such workspaces the user owns, and named none. The account is deleted once each of them has another owner, or no other member, so the operator, or the user who asked, has to find them first. The user finds them only by signing in, which someone who asks the operator for an erasure may not do.
A superadmin gives such a workspace another owner without its owner, or deletes it, by its ID (WORKSPACES-032, WORKSPACES-030), but their list of workspaces searches by a workspace's name alone (WORKSPACES-029, ADR-0155), so finding those that one user owns meant reading every page of it. <!-- part: superadmins -->

A workspace's ID is no personal data, so a log may hold it (OBS-04). Nothing bounds how many workspaces a user owns, and `access::erasable`, which finds that the user owns such a workspace, reads every membership of the user as it locks them (ACCESS-008).

The alternatives were:

- **The count alone**, as before.
- **The IDs in the failure's message**, which the log keeps (OPS-03). It gives the refusal no new shape, but makes one field of one log event as long as the list, which has no bound, and puts the IDs inside a quoted string of a line of JSON, where an operator copies them out one by one.
- **The IDs at one of the two steps alone.** Both refuse alike (ACCOUNTS-041), and an operator may run the second without the first.
- **The first few IDs, and how many more.** The operator would act on the workspaces in rounds, running the subcommand again after each, without knowing how many rounds remain.
- **A search of a superadmin's list by a workspace's owner.** It serves only a fork that keeps superadmins, and a superadmin, where the operator who runs the subcommand already holds the answer. <!-- part: superadmins -->

## Decision

As it refuses an account whose user owns a workspace that has another member, with or without `--confirm`, the subcommand shows the operator the ID of each such workspace, a line each, in the order of their IDs, every one, on its standard output, outside its log, as it shows what the deletion would delete (ACCOUNTS-040, ACCOUNTS-041). The failure's message, which the log keeps, still says how many. `access::erasable`, once it has locked the user's memberships, answers the IDs where it answered their number.

The owner decided on 2026-12-02 that the refusal names the workspaces, by their IDs. Where they are shown, at which steps, and that every one is, were decided as the developer's choice within it.

## Consequences

- The operator acts on each workspace by its ID, or tells the user which ones to transfer or delete, and then runs the subcommand again.
- A superadmin transfers each to another of its members, or deletes it, through their routes, which take the ID (WORKSPACES-032, WORKSPACES-030). <!-- part: superadmins -->
- The log records that the subcommand refused, and how many workspaces refused it, but not which: those are shown to the operator who ran it, and to no one else.
- An operator's subcommand that refuses can show lines too, which `main` prints outside the logs, as it prints those of one that finished (OPS-03).
- At `--confirm`, the IDs are those of the read that refused: the step's own, or the deletion's, which reads the memberships again and can find a workspace that the user came to own meanwhile.
- The user's own deletion answers as before, 409 `auth.owns_shared_workspace`, naming no workspace (AUTH-023).

## Status

Proposed.
