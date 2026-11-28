# ADR-0051: Settings stay on the server, and tasks run from a developer's machine

## Context

The reference deployment has settings, such as its addresses and the services it chooses, and secrets, such as the database's passwords and the backups' passphrase, which the tasks on the server read. They could be kept in three places. The repository can't hold the secrets. One developer's machine would leave the deployment to that developer alone. The server holds them for every developer who reaches it, and a task run from any machine finds them there.

## Decision

The settings and the secrets stay on the server, in one place. Every task on the server, its setup included, runs from a developer's machine, through `just` over Secure Shell (SSH), and none needs a shell on the server. `just server-setup` writes the settings and the secrets that the operator holds, asking for each one that the settings' choices need, and generates others, such as the backups' passphrase; no deploy writes those, while a deploy generates the two keys that a service needs the first time it needs each (OPS-19). The commands that a document may name for the operator to run on the server are ADR-0054's.

## Consequences

- A server is set up and checked the same way every time, also by a developer who has never set one up (OPS-19).
- The server needs no checkout: `just deploy` sends it the release's files.
- Losing the server loses its settings and secrets with it, so backups.md lists those that an operator keeps a copy of elsewhere.

## Status

Accepted.
