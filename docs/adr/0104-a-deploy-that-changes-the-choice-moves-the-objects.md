# ADR-0104: A deploy that changes the files bucket's choice moves the objects

## Context

The setting `FILES` chooses the bundled files bucket or a provider's (ADR-0098). A deployment that changes it while files are stored needs their objects in the bucket it chooses, and its serving replicas go on storing uploads in the old one until the deploy's new replicas serve in their place.

The alternative was for the operator to copy the objects before the deploy, while the serving replicas went on storing uploads in the bucket that the copy had passed.

## Decision

A deploy that changes `FILES` copies each object of the bucket that the serving replicas use into the one it chooses, before its replicas start, and again once the replicas that used the old one have stopped, deleting nothing. A deploy records which bucket its serving replicas use, and the next deploy goes on with a move that didn't end. The bundled bucket's key pair has files of its own, so a provider's key pair stays in place while `FILES` changes.

## Consequences

- An upload stored in the old bucket while the deploy ran reaches the new one, in the second copy.
- The old bucket keeps every object, since the move deletes nothing.
- The deployment carries a script that moves objects, and the state of a move, which outlasts a deploy; an end-to-end test moves files from the bundled bucket to a provider's and back.

## Status

Superseded by ADR-0106.
