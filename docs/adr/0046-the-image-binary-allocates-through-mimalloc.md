# ADR-0046: The image's static binary allocates through mimalloc

## Context

Under musl's own allocator, a replica of the image grew its memory with every request it served, until the first run of the load test reached the container's memory limit, which killed the replica. ADR-0043 had weighed musl's allocator by throughput alone. The growth followed the number of requests, not their rate, and came with the telemetry pipeline's allocations, while the same code built natively for another platform, with that platform's allocator, stayed flat. The cause was musl's allocator under this workload, in which the threads that serve requests allocate what the exporters' threads free.

Two alternatives lost. jemalloc's build, through autotools, cross-compiles with zig less simply. glibc, on a base that holds a C library, is what ADR-0043 turned down.

## Decision

The image's static binary, built for the musl targets alone, allocates through `mimalloc`, a small C library under the MIT license (architecture, §10). The builds for development and the tests keep their platform's allocator, and don't compile `mimalloc`: `crates/app/Cargo.toml` takes it only for musl.

## Consequences

- A replica's memory stays flat under load, and `just load-test` measures its capacity on the image itself (OPS-16).
- The image's build compiles one more C library.
- The integration tests run under their platform's allocator, and the end-to-end tests and the load test under the image's.

## Status

Accepted.
