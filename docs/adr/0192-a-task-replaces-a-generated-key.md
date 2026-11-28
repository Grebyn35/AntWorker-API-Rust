# ADR-0192: A task replaces a key that a deploy generated

## Context

A deploy generates two keys the first time a service needs each: the key of the API's keyed hashes, and the one under which Grafana hashes its sessions' tokens and encrypts what it stores. Nobody holds a copy of either. Requirement 11.2.2 of the Application Security Verification Standard (ASVS) asks that a key can be replaced, such as when someone else may have read the server's files, and neither could be.

The alternatives were:

- a command that the operator runs on the server, which OPS-19 keeps from changing a secret;
- a question of the server's setup for each key, which would ask at every run of the setup for two keys of which nobody holds a copy.

## Decision

A task, `just replace-key`, writes a new key in the place of one of the two that a deploy generates, and refuses another secret's name; the next deploy gives the new key to the services that read it (OPS-19). `docs/operations/deploy.md` says what a new key of each kind ends.

## Consequences

- Either key can be replaced from the developer's machine, as every other task on the server runs.
- The services that run keep the key they started with until the next deploy, which starts the replicas, or recreates Grafana, with the new one.
- A new key ends what the old one made, such as the codes that emails carried before the deploy, or Grafana's viewers' sessions.

## Status

Accepted.
