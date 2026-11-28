# ADR-0230: A permission's name is no closed set of the contract

## Context

The API gives permissions by their names, such as `members.read`: in a workspace's `permissions`, in the `permission` of an audit log's `access.denied` entry, and in an operation's `x-permission` (API-11). Within `/v1`, a response's closed set gains no new value (API-18). A fork's new module adds permissions of its own, as it adds events and audit actions (ADR-0214).

The alternative was to make the names a closed set, under which each new module's permissions would be a change that needs `/v2`.

## Decision

A permission's name is no closed set of the contract, and no schema lists the names: the access spec lists the template's, and a module adds its own (API-11). A client passes over a name that it doesn't know, and a new permission's name is no breaking change (API-18).

## Consequences

- A fork adds modules with permissions of their own within `/v1`.
- Every client has to pass over a permission's name that it doesn't know.
- No schema of the document lists the names, so the breaking-change diff reads a permission's name only in an operation's `x-permission` (ADR-0211).

## Status

Accepted.
