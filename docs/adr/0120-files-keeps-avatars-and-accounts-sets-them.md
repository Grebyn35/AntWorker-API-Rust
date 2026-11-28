# ADR-0120: `files` keeps each user's avatar, and `accounts` sets and removes it

## Context

An avatar is part of how a user appears to others, as their name is, so a change of it should reach clients as a rename does, and move the record's `ETag`. Its image needs what an upload has: the check of its kind, the scan, the bucket and a public download, all of which `files` holds. `accounts` reads the avatars, to give each record and profile its link, so `files` can't use `accounts` (ARCH-05).

The alternatives were:

- a public file of the user's own, which their list, reads and deletions of files would have to leave out, with a name and a visibility that it doesn't need, and through whose deletion the avatar could go with no entry or event of the profile's;
- `files` serving the avatar's routes, whose events couldn't be those of a rename, and whose change couldn't move the `ETag` of the record that shows it.

## Decision

`files` keeps each user's avatar, one at most, in a table of its own, `avatars`, with its bytes under the prefix `avatars/`, and serves it publicly at `/v1/public/avatars/{avatar_id}`, under a new ID for each image (FILES-024, the files spec's Avatars). `accounts` sets and removes it through `PUT` and `DELETE /v1/users/me/avatar`, moves the user's `version` with it, records its entries in the user's own log, and publishes `user.updated` and `member.updated`, as a rename does, and its record and `profiles` carry `avatar_url` (ACCOUNTS-008 to ACCOUNTS-011, the accounts spec's Avatars).

## Consequences

- An avatar has no name, no visibility but public, and no place in its user's list of files, whose routes never find it.
- A client shows an avatar with an `<img>` that sends no credential, and its link never expires.
- A new image has a new ID, and with it a new link, so no client or shared cache takes an older image for it.
- A replaced or removed avatar's bytes go after the delay of ADR-0093, as every unreferenced object's do.
- A workspace's picture follows the same design (ADR-0149).

## Status

Accepted.
