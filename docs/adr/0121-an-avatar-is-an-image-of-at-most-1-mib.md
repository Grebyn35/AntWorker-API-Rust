# ADR-0121: An avatar is an image of at most 1 MiB

## Context

Every member list downloads the avatar of each member it shows, so an avatar's size is paid many times over, by every client that shows it. An avatar comes with no name, so no extension can tell its kind. A photo that a client shrinks to the size it shows, such as 512 pixels square, takes about 100 kilobytes as a JPEG or a WebP, and at most about 800 as a PNG.

The alternatives were:

- `FILE_MAX_BYTES`, 10 MiB by default, the limit of a file's upload, which every member list would then pay for each member;
- any type that a file may have, which no client could show as an avatar.

## Decision

An avatar is a PNG, JPEG, GIF or WebP image of at most 1 MiB, a limit fixed in the code rather than a setting, so a client shrinks a photo before it sends it (ACCOUNTS-009, the accounts spec's Avatars). Its kind is found from its bytes alone: each image kind's check is the signature that its bytes start with, which no two image kinds share (the files spec's Avatars).

## Consequences

- A body of more than 1 MiB is refused before it is stored, and so is one that is no such image.
- A member list's avatars cost each client at most 1 MiB a member, and far less for a photo that the client shrank.
- A fork that wants larger avatars changes the limit in the code, `AVATAR_MAX_BYTES`.
- A workspace's picture takes the same kinds and the same limit (ADR-0149).

## Status

Accepted.
