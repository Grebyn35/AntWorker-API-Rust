# ADR-0214: A new alternative of a response is growth

## Context

Within `/v1` the API only grows: the rule lists the changes that are additive, and removing or changing anything else that exists needs `/v2` (API-18). Some responses list their alternatives, one for each kind of item they may hold: the schema of a stream's frame lists a frame type for each event, and that of an audit log's entry an alternative for each action. Read to the letter, the rule counted a new event or a new action as a change of what exists, which needs `/v2`. A fork's new module brings events and actions of its own, so after the fork's first final release no new module could bring either without `/v2`.

The alternative was the rule read to the letter, with that cost.

## Decision

A response that lists its alternatives grows within `/v1` by a new one, as the stream does by a new event and an audit log by a new action, and a client passes over one that it doesn't know (API-18). A new value of a response's closed set, such as a role, still needs `/v2` (API-18).

The breaking-change diff takes the new alternative and refuses the new value (ADR-0211).

## Consequences

- A fork adds modules, with their events and their actions, within `/v1` after its first final release.
- Every client has to pass over an event or an action that it doesn't know, since any release may bring one.
- The two kinds of list read differently: a schema's `oneOf` may gain a member within `/v1`, and a response's `enum` may not gain a value, so where a response holds a set of values decides how it may grow.

## Status

Accepted.
