# ADR-0248: Subcommands refuse to start while `TOKIO_WORKER_THREADS` is set

## Context

`platform::config` loads every setting (OPS-01), and startup refuses environment variables by which a library would configure the API outside its settings, such as the OpenTelemetry variables that `.env.example` says must be unset (PLATFORM-065). tokio, the async runtime, reads `TOKIO_WORKER_THREADS` by itself for the runtime's worker threads, and panics on a value that it can't read, while a failure at startup is logged in one format and panics nowhere (OPS-03).

Two alternatives lost. Reading the variable as tokio does, and failing startup on the values that it panics on, would leave a variable that no setting names giving the runtime its worker threads. A setting of the API's own for the worker threads is one that no deployment has asked for (OPS-02).

## Decision

A subcommand that runs on the async runtime, each one but `health` and `openapi`, refuses to start while `TOKIO_WORKER_THREADS` is set, to any value, an empty one too, and fails as a step of startup (PLATFORM-109, OPS-03). Without the variable, the runtime has the worker threads that tokio gives it. The decision covers tokio's variable alone: the options that mimalloc, the allocator of the image's binary, reads from the environment stay the library's to read.

## Consequences

- No startup ends in tokio's panic on its variable, and the refusal names the variable.
- A deployment can't tune the runtime's worker threads without a setting that its fork adds.
- An environment that sets the variable for another program stops the API's startup until it is unset.

## Status

Accepted.
