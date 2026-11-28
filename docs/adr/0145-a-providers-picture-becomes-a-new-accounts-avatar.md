# ADR-0145: A provider's picture becomes a new account's avatar through a job

## Context

A provider gives a picture for its user, so an account that registers through it can start with that picture as its avatar. The picture's address comes from a third party, so fetching it is a request to a server that the API doesn't control, which may be slow, fail, redirect anywhere, or answer with something other than an image.

The alternatives lost:

- A fetch in the registration's request, after its commit, which would keep the registration waiting on a third party's server, and cost the avatar for good whenever that server failed for a moment.
- The provider's address as the avatar's link, which would send every viewer's browser to the provider.

## Decision

A registration through a provider that gives its user's picture enqueues the job `accounts.copy_picture` in its unit of work (ACCOUNTS-028, AUTH-092). The job fetches the picture through the untrusted client, from the hosts alone that the providers name for their users' pictures (AUTH-097, SEC-10), and stores it as an avatar's upload is stored, only while the account has no avatar (ACCOUNTS-028, ACCOUNTS-030). It gives the picture up after its fifth attempt, with no dead letter, the failed job that an operator is told of (ACCOUNTS-029).

## Consequences

- The registration waits on no third party's server, and a server that fails for a moment costs no avatar, since the job retries.
- A picture that a third party doesn't serve leaves no dead letter, which would page an operator for what no operator fixes: the job logs and counts each failure that it ignores (ACCOUNTS-029).
- An avatar that the user sets while the picture is fetched stays (ACCOUNTS-030).
- A picture at a host that no provider names isn't copied, so a fork whose provider moves its users' pictures to another host adds the host to the provider's file.
- A sign-in to an account that exists, and a link, hand no picture on (AUTH-092).

## Status

Accepted.
