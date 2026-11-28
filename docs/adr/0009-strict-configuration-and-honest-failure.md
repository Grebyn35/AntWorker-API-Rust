# ADR-0009: Strict configuration and honest failure

## Context

A setting that is read leniently fails late or never: an empty value counts as set, a misspelled value falls back to a default, a number out of range is taken, and the instance starts and fails at the first request that reads it, or serves while it does the wrong thing. Settings that no two deployments would set differently make a fork's configuration harder to read without letting it change anything. A feature that a deployment turned off and that answers with success, or with a 500, misleads a client, and a readiness probe that checks nothing sends requests to an instance that can't serve them.

The alternative was a default for every setting, so that an instance starts with none. It makes a first run easier, but a default that is unsafe in production reaches production unnoticed, and `just setup` already writes a development `.env`, with generated secrets (OPS-20).

## Decision

- Configuration is loaded once at startup into typed values: values are trimmed, an empty value counts as unset, numbers are range-checked, a value of a closed set has one spelling, and a required setting, `ENVIRONMENT` among them, has no default (OPS-01).
- A setting exists only if two deployments would set it differently; any other value is a constant in code, and each setting that a deployment sets is documented, the API's in `.env.example` (OPS-02).
- A failure that ends a subcommand, at startup or in its work, is reported in one format, with the message `startup failed`, and the process exits with code 1, without a panic (OPS-03).
- A route whose feature is turned off answers 503 `request.feature_disabled`, and the capabilities endpoint gives a boolean for each feature that a deployment can turn off, `true` while it is on (OPS-04, SYSTEM-001).
- Liveness means the process runs, and readiness that the database answers the listener and the instance isn't draining (OPS-05).

## Consequences

- A misconfiguration stops the instance at startup, never in the middle of a request.
- Operators and scripts read one shape of failure.
- A fork adds a setting only for a value that its deployments would set differently.
- A client tells a feature that is off from one that is broken, and the load balancer routes requests only to instances that are ready.

## Status

Accepted.
