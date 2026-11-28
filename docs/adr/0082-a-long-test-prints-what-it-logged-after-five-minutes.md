# ADR-0082: A long test prints what it logged after five minutes

## Context

A wait in an integration test has no bound of its own, so a test that hangs runs until CI's job time limit ends it (TEST-06). The tests' logger keeps each line in the process's memory, and the test runner prints a test's output only once the test ends, so a hung test would show only its name, with nothing to tell where it waits.

The alternatives were:

- A process for each test, with a timeout that ends it and prints what it captured, as cargo-nextest offers. It bounds each test by a guess, which TEST-06 rules out, and it would set the tests' telemetry and the template database up once for each test rather than once for each process.
- A handler of the signal that CI's cancellation may send the test binary. GitHub doesn't document whether its runner signals the test binary or only the step's shell.

## Decision

Once a test that runs the API in process has run for 5 minutes, the test support prints what it has logged so far, the panics of its tasks included, then each line it logs, until the test ends (TEST-06). A watch that the tests' telemetry starts for the thread of each such test does it, and reads the lines that the test's thread wrote. The watch only prints, and decides no outcome: a hung test still fails when the job's time limit ends it.

## Consequences

- A test that hangs in CI shows what it logged before its job ends, and still holds the job until the time limit ends it.
- A test's lines are those of the thread that the test runner runs it on, where its runtime runs its tasks, so lines that a thread of blocking work writes for it are left out.

## Status

Accepted.
