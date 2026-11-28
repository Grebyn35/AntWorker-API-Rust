# ADR-0106: Files' bytes go to a provider's bucket, and no deployment bundles one

## Context

ADR-0098 let a deployment bundle its files bucket on the server, as it may bundle its database. The bundled bucket needed a provider's bucket anyway, for its copy off the server, so an operator set up the same kind of bucket and key pair either way, and it added much to the deployment: a bucket server, a copier that encrypted each object, a restore of the copy onto a new server, the removal of files whose bytes the copy lacked, a move of the objects when the choice changed, a certificate of its own and their alerts (ADR-0099 to ADR-0101, ADR-0104, ADR-0105). Nine gaps of that kind were found as its first build ended. What it alone bought was that no provider could read the files' bytes.

The alternative was to keep ADR-0098's choice, with all that it added.

## Decision

Files' bytes go to a provider's bucket off the server in every deployment, which the settings `FILES_S3_*` name, and the deployment bundles no files bucket (deploy.md's Choosing the services and The files bucket). The provider encrypts the bytes at rest with keys of its own, and can read them, as a managed database's provider can read its data (OPS-17, and the threat model's row of the files bucket's provider). A provider that doesn't answer fails the routes of files' bytes, with 503 (FILES-012).

The database keeps its choice of a bundled Postgres: bundling it saves the cost of a managed database, where a bundled files bucket saved no provider's bucket, it keeps every query on the server, and its backups' bucket is on no request's path.

## Consequences

- A deployment sets up one bucket and key pair for files, whichever database it runs, and runs no bucket server of its own.
- The provider's durability is the files' durability: the backups hold the files' rows, never their bytes.
- The bucket keeps what is deleted or replaced in it for `BUCKETS_KEEP_DELETED_DAYS` days, where the server's key pair can't remove it, unless the setting is 0, and an operator writes it back from there (OPS-22, ADR-0202, FILES-028).
- Development and the tests run SeaweedFS from the repository's `compose.yaml` as their bucket, with no provider.

## Status

Accepted.
