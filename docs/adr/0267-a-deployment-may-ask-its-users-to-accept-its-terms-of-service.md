# ADR-0267: A deployment may ask its users to accept its terms of service

## Context

A product with public registration needs a record of which version of its terms each user accepted, and needs to ask again when the terms change: a contract online holds where the user had notice of the terms and took an action that shows their assent to them, such as accepting them, and an acceptance of one version shows no assent to another. For a change of the terms, the law, as the research for this decision read it, asks for notice of the change and a way for the user to leave, and for no new acceptance. None of it is legal advice: a product's own lawyer says what the product needs.

An account registers in more than one place, with a password and through a provider, and a client learns what an account must still do from the answers that hold a session, which `auth` builds in every operation that answers one. A product that added the terms by itself would change that code its own way, and take the template's later changes to it by hand.

The first question was whether the template holds the terms at all, where, and how it tells one version from another:

- **Leaving it to each product**, which costs nothing now and leaves each product the change above.
- **An optional part**, which a fork without terms leaves out, with its table and its routes. A part's markers would stand on each registration and on each answer that holds a session, and each part adds a run of `just check-removable` to every push to `main`. A part is worth that for what a fork without it would still run and serve, and a deployment without terms serves two routes that answer 503, compares the version that a registration names with none, and writes the document of a user's acceptances into each export, with no record where the user accepted none. <!-- part: removal -->
- **A module of its own**, which would add a module's files and an edge from `auth` to it for one table and two routes, where `accounts` holds the user's record already, which an acceptance belongs to.
- **Versions that sort**, such as dates, of which an acceptance of a later one counts for an earlier one. A deploy that names an earlier version again, as a rollback of a mistaken change does, would then pass an account that registered while the later was in force, which never accepted the earlier.

The second was what the API does with an account that hasn't accepted the version in force:

- **Refusing every request but those of a list of routes**, as it refuses an account that must still prove its address (ADR-0067) or set up a second factor (ADR-0133). The owner decided that a user who refuses a change of the terms still leaves with their data, so the list would hold every step of leaving: re-authenticating, an export's request, reads and download, and the account's deletion. An account that owns a workspace with another member deletes itself only once it has transferred or deleted the workspace (ACCOUNTS-012), so the list would hold those two as well, with the list of the members whom the workspace is handed to, and the setup of a second factor where a deployment requires one. A build of this design was withdrawn: each of the two passes of its review found a step that its list lacked, and a fork that adds a step of leaving would have to add it to the list too. The two checks beside it list the routes that proving the address and setting a factor up need, and no others: what they ask of an account is a step that its user takes, a code from their mailbox or the setup of an authenticator app, where the terms ask for an agreement, which a user may refuse, so that their list would hold what leaving needs as well.
- **Refusing the workspaces, and serving the account**, by the line that the architecture draws between a product's data and an account's: one rule, and no list. An owner of a shared workspace who refuses the terms could then neither hand it over nor delete it, so couldn't delete their account either, and every change of the version, the correction of a typo among them, would keep every user from the product until they accept.
- **Refusing everything but reading and accepting the terms, and signing out**, as identity services do at a sign-in. A user who refuses then leaves through the product's support, and the template has no task of an operator's that exports or deletes an account.
- **Recording alone**, with nothing required at a registration either. A client that left the acceptance out would then create accounts that never accepted, and one that sent it in a second request couldn't send it for an account that must still prove its address.

What a product does with a user who hasn't accepted a change differs between products: a screen that waits for the acceptance, a notice beside the product, or a period of grace. At a registration there is no such difference, and nothing yet to leave.

## Decision

A deployment names its terms of service with `TERMS_VERSION` and `TERMS_URL`, both or neither, and one that sets neither asks no acceptance of anyone (ACCOUNTS-035). The capabilities give both.

While the deployment names its terms, a registration, with a password or through a provider, names the version that its user was shown, which must be the one in force, and the account's acceptance is stored with the account; a registration that names another, or none, is refused (AUTH-107). After that the API refuses no request for an acceptance that is due. Every answer that holds a session says whether an acceptance of the version in force is due from its account (AUTH-108), and the account accepts through `POST /v1/users/me/terms/accept`, with the version it was shown (ACCOUNTS-037). What a user who hasn't accepted may do meanwhile is the client's to decide.

`accounts` keeps each acceptance in `terms_acceptances`: a row holds the version and the time, and nothing of the request that made it. The entry that records an acceptance in the user's own log, and the event that tells their streams, hold of that request what the entry and the event of any request hold (ACCOUNTS-037). An acceptance counts for the version it names alone. The terms are one document, and the API keeps no text of them, and none of an account's acceptances once the account is deleted (ACCOUNTS-038).

The owner decided the guarantees: the terms in core behind a setting, off by default; one version of one document; no IP address or user agent in the record; the acceptances deleted with the account; and the acceptance required at a registration, and asked for after a change, with no request refused for it.

## Consequences

- A fork turns the terms on by its configuration alone, and both ways an account registers are covered.
- No account that registered while the deployment named its terms lacks an acceptance of the version then in force, whatever client registered it.
- After a deploy that names another version, a client that ignores what its session's answers say lets its user go on with only their earlier acceptance on record: showing the terms, and deciding what waits for the acceptance, is each client's work.
- A user who doesn't accept a change exports their data, deletes their account, and transfers or deletes a workspace that they own, as any user does, since no request is refused for an acceptance that is due.
- A deploy that names another version asks each account that hasn't accepted that version, also where it is an earlier version that the deploy names again. While both colors serve during such a deploy, a request may meet either version.
- A client of a deployment that names its terms sends the version with each registration, and with each sign-in through a provider, since it can't tell beforehand whether that sign-in registers.
- A product that must refuse service until a changed version is accepted, keep the proof of an acceptance after an account's deletion, or take an acceptance of a second document, such as a consent to marketing email, adds it itself.
- An account that an operator's setup of a workspace creates has accepted nothing, which the answer of its first sign-in says while the deployment names its terms. <!-- part: workspace_setup -->

## Status

Accepted.
