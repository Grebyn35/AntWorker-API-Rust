# ADR-0055: A server's packages from apt are the distribution's current ones

## Context

Every input of the build and the tasks is pinned (OPS-11), and every connection that the deployment opens beyond its server uses TLS (OPS-17). `just server-setup` installs packages on the server from apt, Docker's among them, which neither rule had settled.

The alternative was pinned versions, reached over TLS only. Pinned, the packages would miss the system's security updates, which reach the server's other packages. And a distribution's mirrors may serve plain HTTP, over which apt verifies each package by its repository's signature.

## Decision

The packages that `just server-setup` installs from apt, Docker's among them, are the distribution's current ones, as the server's other packages are, and Docker's repository is trusted by its key's fingerprint, which `deploy/server-setup.sh` holds (OPS-11). The server's package downloads carry none of the deployment's data, and apt verifies them by their repository's signature, so they are the server's to configure, beside its time source and its name servers (OPS-17).

## Consequences

- The system's security updates reach Docker as they reach the server's other packages.
- Servers set up at different times may run different versions of Docker. The end-to-end tests' servers have Docker already, so a change to its installation runs on a new Debian or Ubuntu server before it merges (OPS-19).
- A package's integrity rests on apt's check of its repository's signature, not on the transport.

## Status

Accepted.
