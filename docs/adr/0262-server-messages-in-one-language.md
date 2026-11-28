# ADR-0262: Server messages in one language

## Context

A client shows its users the API's outcomes in their language. The API could localize what it writes, by a request's preferred language, but that puts every product's copy and its translations in the API, where each change of a sentence becomes a release of the server, and each message's meaning has two homes.

## Decision

The API writes its messages in one language, and doesn't localize them. A client localizes by what the contract makes stable: a problem's `code` (ERR-09), whose `detail` is for humans and may change, and a frame's event name (API-19). The emails that the API sends are written in that one language too.

## Consequences

- A client holds its own translations, keyed by codes and event names, so the API's wording can change without changing what a client shows.
- A fork that must send email in its users' languages changes its templates and their rendering itself, which no rule of the template settles.

## Status

Accepted.
