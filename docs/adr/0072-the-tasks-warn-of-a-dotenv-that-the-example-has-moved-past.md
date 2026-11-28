# ADR-0072: The tasks warn of a `.env` that `.env.example` has moved past

## Context

`just setup` writes `.env` once, with generated development secrets (OPS-20). Later commits add settings to `.env.example`, and change the development values of others, and an existing `.env` gets none of it: the API may then refuse to start for a setting that `.env` lacks, or start with a value that the example has since changed, with nothing to say why. Each developer of a fork keeps a `.env` of their own.

The alternatives were:

- Regenerating `.env`. It gives new passwords, which the existing development database doesn't have, so it means deleting that database too.
- A warning of every value that differs from the example's. A developer who chose a value of their own, such as another log level, would get the same warning at every run, which teaches them to ignore it.

## Decision

`just setup` and `just dev` warn of each setting of `.env.example` that `.env` lacks, and of each that `.env` still sets to a value that `.env.example` once had and has since changed, as git's history of the example shows (OPS-20). A value that the example never had is the developer's choice, and draws no warning. A generated secret's value differs by design, so a generated secret draws a warning only when `.env` lacks it. A warning names the setting and the example's value, unless that is a generated secret's placeholder, and never `.env`'s value, which may be a secret.

## Consequences

- A developer learns of a setting that a later commit added or changed, without losing their database or the values they chose.
- The warning keeps no state of its own: git's history of `.env.example` tells a value that the example moved past from one that the developer chose. Without that history, as in a copy of the files alone, only a missing setting draws a warning.
- The tasks only warn: `.env` stays the developer's to edit.

## Status

Accepted.
