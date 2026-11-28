# ADR-0150: With email off, the setup subcommand creates no account

## Context

The setup subcommand creates a workspace for its owner each time an operator runs it (ADR-0065). With email on, it creates the owner's account when no account holds the address, and the owner sets a first password through a reset, whose code proves the address. With email off, a reset answers 503 (ADR-0009), so an account that the subcommand created could never get a password.

The alternatives lost:

- A one-time code that the subcommand prints for its operator to hand over, which a reset would take with email off. It needs a secret in the operator's terminal and its logs, a reset route that serves those codes alone while email is off, a life long enough to hand over, where requirement 6.5.5 of the Application Security Verification Standard (ASVS) gives a code sent out of band 10 minutes, and a way to issue another once one lapsed.
- A first password that the operator chooses, which requirement 6.4.1 of ASVS lets work only until its first use, and 6.4.6 keeps an administrator from choosing, so every such account would need a password that must be changed, which the API has no mechanism for.
- A subcommand that refuses while email is off, which would leave a deployment whose workspaces only an operator sets up with no way to create one, where ADR-0067 keeps email optional.

## Decision

With email off, the subcommand creates no account: the workspace goes to the account that holds its owner's address, which has an identity, whether or not it proved the address, and a run for an address that no account holds, or for an account without an identity, sets nothing up, so the owner registers first (WORKSPACES-026). With email on, it creates the account, whose owner sets a first password through a reset (WORKSPACES-024). An owner who signs in through a provider alone signs in first, which registers their account, in either case.
The workspace so reaches the account that holds the address, as an invitation does (ADR-0067). <!-- part: invitations -->

## Consequences

- The subcommand prints no secret, and an operator hands none over.
- With email off, whoever registers an address first holds it, so an owner whose address someone else registered tells the operator, who then doesn't run the subcommand for that address.
- An account that a run created while email was on, which has no identity until its owner sets a password, is refused once email is off.

## Status

Accepted.
