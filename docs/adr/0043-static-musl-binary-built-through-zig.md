# ADR-0043: The image's binary is static against musl, built through zig

## Context

The image holds the API's binary on a minimal base (OPS-13), and each pipeline run builds it once, for linux/amd64 and linux/arm64 (OPS-12). The binary has to be built for both platforms, and linked against some C library or none.

The main alternative was a binary linked against glibc, on distroless's base that holds a C library. Its cross build for the second platform needed packages from apt, which the build couldn't pin, and its base brings the C library's vulnerabilities into every scan of the image. A binary against musl had one known risk, its allocator, which a measurement of throughput under load found as fast as glibc's.

## Decision

The image's binary is static, compiled against musl for both platforms on one machine, with zig through cargo-zigbuild, and copied onto distroless's static base, which has no shell, package manager or C library, and holds the operating system's certificate store and time zone data (architecture, §10; OPS-13). cargo-chef keeps the compiled dependencies cached, and cargo-auditable records the binary's crates in it, so the scans and the software bill of materials (SBOM) see them.

## Consequences

- One build stage, on the builder's own platform, compiles both platforms' binaries, with no emulation.
- The image holds no C library, and the image scan reads the crates the binary records beside the base's packages (SEC-15).
- Measured over many requests rather than by throughput, musl's own allocator let a replica's memory grow, which ADR-0046 settles with another allocator.

## Status

Accepted.
