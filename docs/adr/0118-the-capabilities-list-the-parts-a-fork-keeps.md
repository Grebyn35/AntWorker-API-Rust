# ADR-0118: The capabilities list each part of the template that the fork keeps

## Context

The template's parts change what a client offers: a fork without `files` has no uploads to offer, for one. A client that serves several forks, or a fork's own client as the fork's parts change, has to learn which parts its API keeps, and offer only what they hold.

The alternatives were:

- a field of the capabilities that names the workspace shape, which couldn't state a fork that leaves out a part that no shape needs, or that adds a part of its own;
- a client that reads which routes answer, which ties every client to the API's paths.

## Decision

The capabilities endpoint's `features` holds, beside each feature that a deployment can turn off, a member for each part of the template that changes what a client offers and that the fork keeps, under the part's name, `true` while the fork keeps it, and absent from a fork that leaves the part out (SYSTEM-001, the system spec's Capabilities). A part whose feature a deployment can turn off has that feature's member instead, and the OAuth providers are listed in `sign_in_providers`, not in `features`.

## Consequences

- One client serves every fork, whatever parts it keeps.
- A part's member is never `false`, so `false` keeps meaning a feature that a deployment turned off, and absence one that the API lacks.
- A part that changes nothing that a client offers has no member.
- The members tell nothing that the routes don't already: a route that a fork left out answers 404, where one that it kept asks for a credential.
- A part's member stands on lines that carry the part's marker, so a removal of the part deletes it with them. <!-- part: removal -->

## Status

Accepted.
