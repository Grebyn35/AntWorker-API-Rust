# ADR-0219: A release's tag must match the version that its image names

## Context

`verify-release` checks that the image a version's tag names was signed by a run of `ci.yml` on `main`. On that check alone, every image that such a run signed would pass, so whoever can write to the registry could put the image of an earlier release, with a vulnerability that a later one fixed, under the later version's tag, and a deploy of that version would verify the image and run it.

The alternative was a signature that names the version, as an annotation, to which the pinned cosign can hold a verification. No release signed before carries one, so none of them would verify again, and only a release could show that the release's own run signs and verifies with it.

## Decision

`verify-release` holds a release's tag to the version that each platform's image names as its own, in its label `org.opencontainers.image.version`, which the build sets and which the signature covers with the image index, and refuses an image that names another version or none (OPS-12, [release.md](../operations/release.md#verifying-a-release)).

## Consequences

- The image of one release can't verify under another release's tag.
- A release is signed as it was without the check, and what it publishes is unchanged.
- The check rests on the build setting the label to the app's version, so a build that stopped setting it would fail every verification.
- A check of the label can be tried with a registry on a developer's machine, without a release.

## Status

Accepted.
