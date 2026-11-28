# ADR-0117: `files` is a part that a fork without uploads leaves out

## Context

Whether a product has uploads is the product's choice, made once, as its workspace shape is. A fork without uploads that kept `files` would still run what `files` needs: the scanner, which holds about 1 gigabyte of memory, and 2 while it loads new signatures, and a provider's bucket with its key pair, which a deployment with a managed database needs for nothing else. It would also serve routes through which any signed-in user stores files and makes them public under the product's domain, though no client of its own offers them.

The alternatives were:

- keeping `files` in every fork, as a core module, since the avatars and the workspace pictures depend on it, which leaves those costs to each fork without uploads;
- a setting that turns uploads off in a deployment, which keeps the code in a product without uploads, and doubles the states that each route of `files` is tested in.

The first one's reason doesn't hold, since a fork leaves a part out whole: each line that the part adds to the core carries its marker, which the removal deletes with the part (ADR-0073), so the avatars and the pictures go with `files`. <!-- part: removal -->

## Decision

`files` is a part of the template, which a fork without uploads leaves out with all that exists only for it: its tables and routes, its bucket and its scanner in the deployment, and the avatars and the workspace pictures, whose images it keeps.
It is an optional part, which a fork leaves out by not naming it to `just keep` (ARCH-07), and what `files` alone uses of `platform` and of other modules goes with it (ADR-0119). <!-- part: removal -->
A client reads whether its API keeps `files` from the capabilities (ADR-0118).

## Consequences

- A fork without uploads runs no scanner and no files bucket, and serves no route that stores a user's files.
- In such a fork, a user has no avatar, and a workspace no picture.
- A fork that wants avatars or workspace pictures keeps `files`, with its scanner and its bucket.
- Each line of the core that exists only for `files` carries its marker, and the run of `check-removable` for a product without uploads checks a copy without it. <!-- part: removal -->

## Status

Accepted.
