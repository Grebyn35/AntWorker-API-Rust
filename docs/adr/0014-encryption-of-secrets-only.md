# ADR-0014: Field-level encryption of secrets only

## Context

Data at rest can be encrypted by the application, column by column, or below it, by the disks, the managed database and the object storage that hold it. Encryption by the application protects a value from whoever reads the database's files or its backups without the key, but not from the running application, which holds the key, nor from anyone who controls it. It also costs every column that it covers: an encrypted column can't be searched or sorted in SQL, an email needs a separate hash to be looked up by, and those hashes have to be rotated with the key. The options considered:

- (a) Encrypt personal data, such as names and emails, at the application level, with associated data, rotation of the lookup hashes and reliable reports of each rotation.
- (b) Encrypt only secrets at the application level, those the API must read back, and rely on storage-level encryption for everything else.
- (c) No encryption at the application level.

Option (a) protects little for what it costs every developer who adds a column. Option (c) would leave a secret that the API reads back, such as an authenticator app's, in plain text in every dump and backup of the database. The General Data Protection Regulation (GDPR) asks for security appropriate to the risk, and names encryption as an example, without requiring it of columns; this is an engineering reading, not legal advice.

## Decision

Option (b). A secret stored in the database that the API must read back is encrypted with AES-256-GCM under a versioned key, with associated data that binds it to its table, its column and its row, and no other column is encrypted at the application level (SEC-02, AUTH-066). Every connection that the deployment opens beyond its server uses TLS, and stored data is encrypted below the API: on encrypted disks, by a managed database and a bucket that encrypt what they store, and in backups encrypted before they leave the server (OPS-17).

## Consequences

- Columns of personal data are read, searched and sorted in SQL like any other, and a new column of personal data needs no encryption of its own.
- A dump or a backup holds the secrets that the API reads back only encrypted, and a ciphertext moved to another row opens nowhere (AUTH-066).
- What protects personal data at rest is the deployment's storage, which `docs/operations/deploy.md` requires of a server and its providers, not the API.
- A key's rotation re-encrypts the secrets alone, which `auth.reencrypt_secrets` does every hour for those that another version holds (AUTH-066).

## Status

Accepted.
