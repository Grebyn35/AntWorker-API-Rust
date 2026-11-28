# ADR-0237: Columns that name a user without a foreign key

## Context

Every column that references a user is covered by a registered personal data contract (DATA-23), and the rule's test compares the contracts' columns with what the migrated schema marks: every foreign key to `users`, and every column commented `personal_data`. A column can name a user without a foreign key, as a job's `user_id` does, or an audit entry's `resource_id` when the entry's resource is a user. The test reads no such column, and it fails a contract whose columns name one, since the schema that it reads lacks it. So the rule didn't say which contract covers such a column, if any.

The alternative was to make every such column one of a contract's columns. The test would refuse that, and it would change what an erasure or an export covers.

## Decision

A column that names a user without a foreign key to `users` is covered by the contract that deletes its rows with the user, or else it keeps only an ID that no row holds once the user is gone, and no contract's columns name it (DATA-23).
- `platform`'s contract covers `jobs.user_id` so, since it deletes the user's jobs.
- An audit entry's `resource_id` keeps the ID of a user that the entry names as its resource, while the entry's actor and target go to null through their foreign keys.

The code was left as it was. DATA-23 names such columns, these two among them.

## Consequences

- The contracts' columns, and the test that compares them with the schema, keep to the columns that a foreign key or a comment marks, so the test stays mechanical.
- Which contract covers such a column, or that it keeps only an ID that names no one, is review's to read (DATA-23's Check).
- An ID that names no one may stay after an erasure, as in an audit entry, which the glossary's personal data lets audit entries hold.
- A new column that names a user without a foreign key needs a contract that deletes its rows, or holds only an ID that names no one once the user is gone.

## Status

Accepted.
