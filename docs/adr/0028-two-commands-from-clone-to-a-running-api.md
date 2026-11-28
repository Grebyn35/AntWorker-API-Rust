# ADR-0028: Two commands from clone to a running API

## Context

A fork's developer should have the API running within minutes, on Windows, macOS or Linux, without assembling it from scripts and choices of their own. Registration, a change of address and a password reset send email that carries a code, so development needs a place where that email arrives and can be read, without it leaving the machine. A developer also needs accounts and workspaces to try the API with, a way to read its contract while it runs, and its telemetry in the shape that production has.

The alternatives were to leave the setup to each developer, with a script for each operating system and a choice of Compose profiles, which makes the first hour depend on the developer, and to send development email through a real mail server, which needs credentials of its own and sends the email off the machine.

## Decision

- `just setup` checks the required tools and the versions that the justfile pins, and writes `.env` with generated development secrets. `just dev` starts the services that the API uses and runs it with auto-reload. Both work on Windows, macOS and Linux, with Docker available (OPS-20).
- In development, a mail catcher, Mailpit, receives every email, and nothing leaves the machine (PLATFORM-023).
- `just seed` fills a development database with demo accounts and workspaces through the API's own routes, as a client does, but for what only an operator does, and `seed` refuses in any other environment (SYSTEM-002, SYSTEM-003).
- `just dev observe` adds the observability stack, in the topology of the reference deployment's self-hosted one (OPS-20, ADR-0019).
- The API reference, a page of Swagger UI that shows the running code's OpenAPI document, is served in development only (PLATFORM-052).

## Consequences

- A new developer needs Docker and the tools that `just setup` checks, then runs two commands.
- Email flows run end to end on the developer's machine, and each email the API sent shows on Mailpit's web page ([platform spec](../spec/platform.md#sending-email)).
- A `.env` written once falls behind `.env.example`, so `just setup` and `just dev` warn of the settings that it lacks, or still sets to a value that the example has since changed, as OPS-20 says.
- CI runs the setup on Linux in every run and on Windows every week, while macOS rests on review (OPS-20).

## Status

Accepted.
