# ADR-0081: CPU-heavy work takes one turn per processor

## Context

A password's hash takes a processor whole and holds 19 MiB of memory while it runs (AUTH-014). Without a bound of its own, as many hashes run at once as the concurrency limit lets requests in, so a burst of sign-ins or registrations can take more memory than a replica is given, and end the replica for it. More hashes at once also end no sooner on the same processors.

The alternatives were:

- A bound on the hashes of `auth` alone, beside which a second module's CPU-heavy work would share the processors uncounted.
- A 503 as soon as every turn is taken, which on one processor would refuse a few users who sign in together, where a wait of a few hashes' time serves them.
- A setting for the number of turns, which a deployment would have to keep in step with `API_CPUS`, the CPU limit that the replica's container already states.

## Decision

CPU-heavy work runs at most one at once per processor that the instance may use, which `platform::blocking::Workers` counts from its CPU limit, and the rest waits its turn (PLATFORM-060, OPS-07). The wait has no limit of its own: the route's timeout ends it (PLATFORM-042), the concurrency limit bounds how many requests wait (PLATFORM-039), and a caller that stops waiting gives up its place. Every such work goes through the `platform` helper that moves it to a blocking thread and gives it its turn, and no other code moves work there (CODE-05).

## Consequences

- A burst of CPU-heavy work takes no more memory than one work per processor does, and costs no throughput, since more at once end no sooner.
- A second module's CPU-heavy work shares the same turns, counted.
- Sign-ins beyond what a replica hashes wait until they fill the concurrency limit, which then sheds requests of every route but the health probes (OPS-07).
- Raising `API_CPUS` raises how many hashes a replica runs at once, and so the memory that a burst of sign-ins takes ([deploy.md](../operations/deploy.md#scaling)).

## Status

Accepted.
