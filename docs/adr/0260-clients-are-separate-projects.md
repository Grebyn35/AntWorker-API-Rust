# ADR-0260: Clients are separate projects

## Context

A product built on the template has clients: a desktop app, a web app, a mobile app, or another service. Each has its own build, its own release cycle and its own way of reaching its users, such as a desktop app's auto-updater. A template that held a client would tie every fork to that client's technology, and the API's design would drift towards what that one client needs.

## Decision

The template is the API alone. A client, and how it is built and distributed, is a separate project that uses the API's contract: `openapi.json`, which documents each route under `/v1` with its requests, responses and error codes, and the frames of the stream in its event catalog (API-17). Any client that follows the contract can take the place of another, and nothing in the API is designed around one client.

## Consequences

- The contract is the only interface between the API and its clients, so every behavior a client relies on is one that the specs state and the document describes.
- A fork builds or chooses its clients itself; the template ships no client code, no client build and no updater.
- Support for web clients is part of the API's contract, through the cookie transport and the allowlist of origins (ADR-0061), without the template holding a web client.

## Status

Accepted.
