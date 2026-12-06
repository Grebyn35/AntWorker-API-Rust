# Coverage map

Every foundational area of the API, and where it is decided. This file answers "did we miss anything?" by checking against a fixed list instead of a fresh guess each time.

## Why a coverage map

This map works from established references down, so it covers every area, whether or not a problem has been seen there:

- **The Twelve-Factor App:** how a deployable service is built and run.
- **The Application Security Verification Standard (ASVS) of the Open Worldwide Application Security Project (OWASP):** the areas of application security. Level 2 is the target bar, but for the requirements that it leaves out, as [the security rules](standards/security.md) state (ADR-0026).
- **Google's practice of site reliability engineering (SRE):** monitoring, release engineering, capacity, overload and recovery.
- **Engineering foundations:** the code-level areas every codebase has to decide.
- **Template concerns:** what a forkable skeleton needs that a normal product doesn't.

Every area maps to an architecture decision record (ADR), a rule in [docs/standards/](standards/README.md) (by its prefix, such as `CODE`), a section of [architecture.md](architecture.md), a module spec in `docs/spec/` (`SPEC`), an owner question (`Q`), or "out of scope". An area is added only when a concrete requirement appears, not when a review imagines one.

## Twelve-Factor App

| Factor | Covered by |
|---|---|
| I. One codebase, many deploys | architecture.md §3, ADR-0021 |
| II. Explicit dependencies | `Cargo.lock`, pinned toolchain, `cargo-deny` (ADR-0021) |
| III. Config in the environment | ADR-0009 |
| IV. Backing services as attached resources | ADR-0009, ADR-0020 |
| V. Separate build, release and run | ADR-0021 (build once, promote the digest) |
| VI. Stateless processes | ADR-0020 |
| VII. Port binding | architecture.md §9 (the `serve` subcommand binds one port) |
| VIII. Scale out through processes | ADR-0020 |
| IX. Fast startup, graceful shutdown | ADR-0013, ADR-0020 |
| X. Development and production parity | ADR-0019, ADR-0028 |
| XI. Logs as event streams | ADR-0007, ADR-0010, ADR-0019 |
| XII. Admin tasks as one-off processes | ADR-0022 (binary subcommands), ADR-0015, ADR-0030 |

## OWASP ASVS areas

| Area | Covered by |
|---|---|
| Architecture and threat model | ADR-0022, ADR-0026 |
| Authentication | ADR-0018, ADR-0026, ADR-0061, ADR-0063, ADR-0067, ADR-0139, ADR-0140, the `auth` spec |
| Session management | ADR-0005, ADR-0018, ADR-0061 |
| Access control | ADR-0002, ADR-0003, ADR-0004, ADR-0269 |
| A superadmin's access to every workspace | ADR-0062, ADR-0270 <!-- part: superadmins --> |
| Validation, sanitization and encoding | ADR-0025, ADR-0008 |
| Cryptography and stored data protection | ADR-0014, ADR-0026 |
| Error handling and logging | ADR-0017, ADR-0007 |
| Data protection and privacy | ADR-0006, ADR-0007, ADR-0014, ADR-0031, ADR-0040, ADR-0271, ADR-0274 |
| Secure communication | ADR-0026 (TLS and HTTP Strict Transport Security (HSTS) at Caddy) |
| Supply chain and malicious code | ADR-0021, ADR-0026 |
| Business logic and anti-automation | ADR-0011, ADR-0272, ADR-0273, the spec of each module |
| Outbound requests | ADR-0026 on server-side request forgery (SSRF) |
| Files | the `files` spec, ADR-0106 <!-- part: files --> |
| API and web services | ADR-0008, ADR-0012 |
| Configuration and secrets | ADR-0009, ADR-0026 |

## Operations

| Area | Covered by |
|---|---|
| Monitoring, alerting, tracing | ADR-0010, ADR-0019, ADR-0042 |
| Release engineering | ADR-0015, ADR-0021, ADR-0045, ADR-0103 |
| Capacity, overload and load shedding | ADR-0020, ADR-0081 |
| Background work | ADR-0013 |
| Schema evolution | ADR-0015, ADR-0024 |
| Backups and disaster recovery | ADR-0030, ADR-0044, ADR-0202 |
| Runbooks | ADR-0019 (one per alert), ADR-0030 |

## Engineering foundations

| Area | Covered by |
|---|---|
| Module structure and dependency rules | ADR-0022 |
| Error model | ADR-0017, ADR-0070 |
| Domain types and input validation | ADR-0025 |
| Data access: IDs, time, queries, transactions, concurrency | ADR-0024 |
| Side effects and consistency | ADR-0001 |
| Testing strategy | ADR-0023 |
| API contract | ADR-0008, ADR-0068, ADR-0071 |
| Naming, formatting, comments, file and function size | CODE, DOC |
| Dependency policy, Rust edition and toolchain | CODE-01, CODE-12 to CODE-14, ADR-0021 |

## Template concerns

| Area | Covered by |
|---|---|
| Local development experience | ADR-0028, ADR-0069, ADR-0071, ADR-0072 |
| Fork, rename, add and remove modules, workspace shapes, upstream updates | ADR-0029, ADR-0039, ADR-0091, ADR-0092 |
| Removing the parts that a fork doesn't keep | ADR-0073 <!-- part: removal --> |
| Whether a fork leaves out the tooling of a service that a setting bundles | ADR-0266 <!-- part: removal --> |
| Whether a fork keeps uploads, with avatars and workspace pictures | ADR-0117 <!-- part: files --> |
| The workspaces that superadmins create, and own | ADR-0062, ADR-0066 <!-- part: superadmins --> |
| The setup of a workspace by an operator | ADR-0065, ADR-0150, ADR-0268 <!-- part: workspace_setup --> |
| Terms of service: which version each user accepted, and asking again when they change | ADR-0267, the `accounts` spec |
| Documentation set and Claude Code guidance | ADR-0027, ADR-0264 |
| Template versioning and changelog | ADR-0015, ADR-0029 |
| License | `Q1` |
| The license texts of what the image's binary is built from | ADR-0277 |
| The license texts of the programs that the Postgres image's base holds outside its packages | ADR-0278 |

## Product domains

Each module in [architecture.md §5](architecture.md#5-modules) gets a spec in `docs/spec/` before it is built. [The spec index](spec/README.md#specs) lists the specs that exist.

## Out of scope

Each of these is on record in an ADR:

- Clients, and how they are distributed, such as a desktop app's auto-updater. Each client is a separate project that uses the API's contract (ADR-0260).
- Kubernetes, Amazon Elastic Container Service (ECS) or Fly manifests: the docs state what a platform must offer (ADR-0020).
- An admin console, billing, and multi-region deployment (ADR-0261).
  The API's part in administering a deployment is the `superadmins` module (ADR-0062), which a client may build a console on. <!-- part: superadmins -->
- Localized server messages. Clients localize by error code and event name (ADR-0262).

## Owner questions

| ID | Question |
|---|---|
| Q1 | Which license does the template ship under? None so far (ADR-0265). `cargo-deny` allows only permissive dependency licenses (CODE-13), so selling the template and open-sourcing it both stay possible. |
