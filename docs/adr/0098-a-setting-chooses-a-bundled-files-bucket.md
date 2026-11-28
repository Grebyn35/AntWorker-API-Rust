# ADR-0098: A setting chooses a bundled files bucket or a provider's

## Context

ADR-0094 put files' bytes in a provider's bucket in every deployment. That dropped a choice that the plan of the runtime topology offered: the database, the telemetry and files' storage were each to be bundled on the server or a provider's, chosen by a setting, with no file to edit. Dropping a capability is a change of what the API guarantees, which the standards README's Changing a rule doesn't leave to a developer. ADR-0094's reason, that a bucket on the server dies with it and so needs a copy off it, is the cost of the choice, which the bundled database already pays.

The alternatives were:

- a provider's bucket in every deployment, as ADR-0094 had it;
- for a provider's bucket, a second copy at another provider, against the loss of the provider's account, which doubles what files cost to store, and adds a key pair and a restore to test.

## Decision

The deployment's setting `FILES` chooses a files bucket bundled on the server or a provider's, as the setting `DATABASE` chooses the database.

- The bundled bucket copies each object that it stores, continuously and encrypted, to a bucket of its own off the server, and an object leaves the copy only once the API has deleted it. Losing the server loses at most about the last minute's uploads, as it does of the database's changes, and a restore onto a new server brings the bucket back from the copy.
- A provider's bucket keeps no copy of its own: its provider's durability keeps the bytes, as a managed database's provider keeps its backups, and the delay of ADR-0093 lets a restore of the database find the bytes of every file it brings back. Versioning is recommended.
- The copy's bucket is not the backups' one, which keeps no noncurrent versions, while a files bucket keeps them as long as the delay; each key pair reaches only its own bucket.

## Consequences

- An operator chooses where files' bytes live, as they choose where the database runs.
- With the bundled bucket, the deployment runs the bucket and a copier beside the API, and still needs a provider's bucket, for the copy.
- The copy and a restore onto a new server need designs of their own (ADR-0099, ADR-0100, ADR-0101), and so do a change of the setting while files are stored (ADR-0104) and the bucket's certificate (ADR-0105).

## Status

Superseded by ADR-0106.
