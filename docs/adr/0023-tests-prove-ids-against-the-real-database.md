# ADR-0023: Tests prove IDs, against the real database

## Context

Tests written because someone asked for them prove whatever their author thought of, and nobody can tell which behavior lacks one. Mocks of the code's own services exercise branches that production can't reach, and pass while the real code fails. Tests that apply migrations their own way, or connect with more privilege than production has, pass against a database that no deployment runs. Tests that sleep, or wait for a time they guess, fail at random on a slower machine.

Two alternatives were set aside:

- Coverage as a percentage of lines run: it counts what the tests touched, not which behaviors they prove.
- Mocks of the code's own interfaces, for speed: a mock tests its author's assumptions about the code, not the code (TEST-04).

## Decision

- A test exists to prove a behavior of a module's spec or a rule of the standards, and its name starts with that ID. A check maps the IDs to their tests both ways (TEST-01), and that map, not a percentage of lines, is how the testing rules measure coverage.
- Tests run at three levels: unit tests for logic within the process, integration tests through HTTP against real Postgres and the services that `just services` starts, and end-to-end tests against the built image for the guarantees that cross the system (TEST-03).
- Tests use the real database, routes and services. Fakes stand in for systems outside the codebase, and for the few other cases that TEST-04 lists (TEST-04).
- Each integration test that uses the database runs on a fresh one of its own, most cloned from a migrated template. The production migrator applies the migrations, and the application under test connects as the `app` role, with exactly its production privileges (TEST-05).
- Tests never sleep: time comes from a test clock, and a test acts at states it observes (TEST-06).
- A generated test runs every workspace route against every role, and sends each route that addresses a row by ID the ID of a row in another workspace (TEST-08).

## Consequences

- A missing test is one that the map names, or one that a reviewer names by the clause it would prove (TEST-01).
- What a test proves holds against the real database, under the privileges that production has, rather than against a mock's assumptions.
- Integration tests need Postgres and the other services, which Compose runs, and take longer than unit tests with mocks would.
- A test that fails intermittently counts as failing, and CI never retries a failed test (TEST-06).

## Status

Accepted.
