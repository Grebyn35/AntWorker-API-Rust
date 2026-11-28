# ADR-0094: Files' bytes go to a provider's bucket in every deployment

## Context

The reference deployment needs a bucket for the bytes of the files that users upload. Its database is either bundled on the server or a provider's, chosen by a setting, and the bundled one backs itself up to a bucket off the server. A bucket bundled on the server, chosen by a setting as the database is, would lose its files with the server, so it would need a backup off the server of its own, with a restore to build and test.

## Decision

Files' bytes go to a provider's bucket off the server in every deployment, as the backups do, rather than a bucket bundled on the server. The deployment's settings `FILES_S3_*` name the bucket, its key pair is in secret files that `just server-setup` asks for, a bucket of the operator's own may name its authority's certificate, and `FILE_DELETION_DELAY_DAYS` follows from the backups' reach (ADR-0093). Development and the tests run SeaweedFS in Compose as their bucket, and the end-to-end deployments reach a SeaweedFS on their own server, as their backups do.

## Consequences

- No deployment backs up files' bytes itself: the provider's durability keeps them.
- Every deployment needs a provider's bucket and its key pair, one with a managed database too.
- It took away the choice of a bundled bucket that the plan of the runtime topology had offered beside the database's. Dropping a capability is a change of what the API guarantees, which the standards README's Changing a rule doesn't leave to a developer, so ADR-0098 put the choice back.

## Status

Superseded by ADR-0098.
