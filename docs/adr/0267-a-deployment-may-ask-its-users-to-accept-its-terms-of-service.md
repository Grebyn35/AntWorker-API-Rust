# ADR-0267: A deployment may ask its users to accept its terms of service

## Context

A product with public registration needs a record of which version of its terms each user accepted, and needs to ask again when the terms change: a contract online holds where the user had notice of the terms and took an action that shows their assent to them, such as accepting them, and an acceptance of one version shows no assent to another.

An account comes to exist in more than one place, such as a registration with a password and a first sign-in through a provider. Asking again needs a check as each request is authenticated, in `platform::authn`, beside the two that stand there already: an address that isn't proved (AUTH-025) and a second factor that isn't set up (AUTH-070). A product that added the terms by itself would change that code its own way, and take the template's later changes to it by hand.

The alternatives were these:

- **Leaving it to each product**, which costs nothing now and leaves each product the change above.
- **An optional part**, which a fork without terms leaves out, with its table and its routes. A part's markers would stand on the check of every request and on each answer that holds a session, and each part adds a run of `just check-removable` to every push to `main`. A part is worth that for what a fork without it would still run, and a deployment without terms runs nothing for them, and pays nothing for the check. <!-- part: removal -->
- **A module of its own**, which would add a module's files and an edge from `auth` to it for one table and two routes, where `accounts` holds the user's record already, which an acceptance belongs to.
- **Versions that sort**, such as dates, of which an acceptance of a later one counts for an earlier one. A deploy that names an earlier version again, as a rollback of a mistaken change does, would then pass an account that registered while the later was in force, which never accepted the earlier.
- **An account that refuses new terms and can't leave**, which keeps it from deleting itself or taking its data until it accepts. The owner decided that such an account still leaves with its data: a user who refuses a change of the terms needs a way to leave, and the rights of access and erasure that the General Data Protection Regulation (GDPR) gives a user don't depend on accepting a change.

## Decision

A deployment names its terms of service with `TERMS_VERSION` and `TERMS_URL`, both or neither, and a deployment that sets neither asks nothing of any account (ACCOUNTS-031). The capabilities give both, so a client shows the terms at sign-up (SYSTEM-001).

While the deployment names its terms, `platform::authn` refuses a request of an account that hasn't accepted the version in force with 403 `request.terms_acceptance_required`, but on the routes that verifying an address needs, those that reading and accepting the terms need, those that setting up a second factor needs, and those that leaving needs: deleting the account, requesting, reading and downloading an export of its data, and transferring and deleting a workspace that it owns, one of which the deletion of an account that owns a workspace with another member waits for (AUTH-106). Every answer that holds a session says whether an acceptance is due. The check runs after the check of the address and before the check of a second factor. The routes of accepting pass the check of a second factor too, so an account that owes both does either first, and the routes of leaving don't, so where the deployment requires a second factor, an account without one sets one up before it leaves, and exports nothing on its password alone.

`accounts` keeps each acceptance, the version and the time alone, in `terms_acceptances`, which a user accepts through `POST /v1/users/me/terms/accept` with the version they were shown, which must be the one in force (ACCOUNTS-033). An acceptance counts for the version it names alone. The terms are one document, and the API keeps no text of them, nothing of the request that accepted them but what its entry in the caller's own log records, as every entry does, and nothing of an account once it is deleted (ACCOUNTS-034). The seed accepts the terms as each of its accounts, through the same route (SYSTEM-011).

The owner decided the guarantees: the terms in core behind a setting, off by default; one version of one document; no IP address or user agent in the record; the acceptances deleted with the account; and an account that hasn't accepted them still leaving with its data, a workspace's transfer and deletion among what leaving needs.

## Consequences

- A fork turns the terms on by its configuration alone, and every way an account comes to be is covered, a route that a fork adds among them.
- A deploy that names another version asks every account again from its next request on, and so does a deploy that names an earlier version again.
- While both colors serve during a deploy that changes the version, a request may meet either version.
- A product that must keep the proof of an acceptance after an account's deletion, or a second document with an acceptance of its own, such as a consent to marketing email, adds it itself.
- An account that the deployment requires a second factor of, and that has none, may read and accept the terms, which ADR-0133 didn't list among what such an account is served.
- An owner who owes the terms may transfer or delete a workspace that its other members use, as any owner may.

## Status

Proposed.
