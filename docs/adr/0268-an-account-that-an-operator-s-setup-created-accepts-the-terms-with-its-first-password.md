# ADR-0268: An account that an operator's setup created accepts the terms with its first password

## Context

ADR-0267 requires the acceptance of the terms of service in force where an account becomes someone's, at a registration, with a password or through a provider, and only asks for it once the account is in use, after a change of the terms, refusing no request for it. The setup subcommand creates the account of a workspace's owner, with email on, when no account holds their address, and no registration creates it: it has no identity, and its owner's first way in is a password reset, whose code, sent to the address, sets the first password and proves the address (WORKSPACES-024, AUTH-037). Such an account so came to be used with no acceptance on record, and the answer of its first sign-in asked for one.

No other operation leaves an account without an identity: a registration creates one in the unit of work that creates the account, and the last identity of an account can't be removed (AUTH-088).

The alternatives were:

- **Asking at the first sign-in**, as ADR-0267 left it. The account would come to be used with no acceptance on record, where an account that registered while the deployment named its terms can't.
- **Refusing a session to an account that has accepted no version.** It would refuse too each account that registered while the deployment named no terms, which holds data and has a way in already, so that its user, who refuses, could leave only through the product: the refusal of an account in use that ADR-0267 decided against.
- **An acceptance that the operator gives as the subcommand runs.** The operator isn't the account's owner, so the record would hold an acceptance that its user never made.
- **The reset that sets the first password naming the version**, as a registration names it. It needs one field of the request that gives the account its first way in, and no refusal of an account in use.

## Decision

A confirmation of a reset for an account that has no identity names the version of the terms of service that its user was shown, as a registration does: while the deployment names its terms, one that names the version in force stores the account's acceptance in the reset's unit of work, and one that names another, or none, is refused once its reset code has matched, and its unit of work rolls back (AUTH-109). A reset of an account that has an identity compares no version and accepts nothing.

The owner decided the guarantee: every account that gets its first way in while the deployment names its terms has accepted the version then in force, whether a registration or an operator's setup created it.

## Consequences

- While the deployment names its terms, no account gets its first way in without an acceptance of the version then in force: a registration, with a password or through a provider, and the reset that sets the first password of an account that an operator's setup created each store it.
- A client can't tell beforehand whether a reset gives an account its first way in: it learns it from the refusal, shows the terms, and sends the confirmation again while the code lasts, which counts again in the bucket of the address from the client's (AUTH-039).
- The refusal comes once the code has matched, so it tells that the account has no way in yet only to whoever holds a code sent to its address, which the email of the setup told already (WORKSPACES-025).
- An account that registered while the deployment named no terms has a way in already: a reset of it accepts nothing, and its sessions' answers ask for the acceptance, as ADR-0267 says of a change.
- An account whose owner refuses the terms gets no way in, and keeps the workspace set up for it: no task of an operator's removes an account.
- The request's field and the comparison exist only for the setup subcommand, since no other operation leaves an account without an identity, so a fork without the subcommand has neither.

## Status

Accepted.
