# Architecture

How the API is built: its parts, how they depend on each other, how a request flows through them, and where each rule is enforced. Read this before changing or adding a module.

Each architecture decision record (ADR) is a file of [`docs/adr/`](adr/) whose name starts with its number, and documents cite it by its ID, such as ADR-0001 (DOC-10).

## 1. System context

```mermaid
flowchart LR
  client[Clients] --> caddy[Caddy<br/>TLS, load balancing,<br/>health checks]
  caddy --> api[API replicas<br/>1..N]
  api --> pg[(PostgreSQL 18)]
  %% part: files
  api --> s3[(S3-compatible<br/>object storage)]
  api --> clamd[ClamAV's daemon<br/>malware scanning]
  %% end part: files
  api --> smtp[SMTP]
  %% part: github
  api --> github[GitHub's OAuth]
  %% end part: github
  %% part: google
  api --> google[Google's OAuth]
  %% end part: google
  %% part: openid_connect
  api --> oidc[An OpenID Connect<br/>provider]
  %% end part: openid_connect
  api --> otel[OpenTelemetry<br/>Collector]
  otel --> prom[Prometheus] & loki[Loki] & tempo[Tempo]
  prom & loki & tempo --> grafana[Grafana]
  prom --> am[Alertmanager]
```

- PostgreSQL is the system of record and the only coordination point between replicas (OPS-08). It holds rate limits, idempotency records, job leases, the job queue and the event log. There is no Redis, Valkey or other shared store, and adding one to the template needs an architecture decision record (ADR) showing Postgres can't cope. What commits with a unit of work stays in Postgres in any fork, since a store outside the transaction can't commit with it (ADR-0001): events, jobs, audit entries and idempotency results. What doesn't, the rate-limit counts and any cache, sits behind one type of `platform` each, so a fork that moves one to a shared store changes that type and the composition root, and no module.
- Object storage holds file bytes. Uploads and downloads use it during the request, and deletions go through background jobs. <!-- part: files -->
- ClamAV's daemon scans each upload for malware during its request, before the upload is stored. <!-- part: files -->
- The Simple Mail Transfer Protocol (SMTP) delivers email, and only background jobs reach it. No request waits for an email to send (ADR-0001).
- A client's telemetry reaches the collector through the API: its telemetry proxy forwards the spans, the log records and the metrics of a user who consents, on a receiver and through pipelines of their own (ADR-0007, ADR-0175, ADR-0177, ADR-0179). <!-- part: client_telemetry -->
- The observability stack is always part of the codebase, and turning it on at runtime is optional.

## 2. Principles

1. **Mechanisms live in `platform`, policy lives in modules.** `platform` knows how to run a transaction, deliver a job or render an error. It does not know what a workspace member may do.
2. **One way to do each thing.** There is one transaction API, one error path, one authentication extractor, one authorization check and one outbound HTTP client of application code for each of the two kinds of address that SEC-10 tells apart. A second way needs an ADR.
3. **Enforce rules with the compiler first, then tooling, then review.** Visibility, types and crate boundaries come first. Clippy and CI scripts come second. A rule that only review can check is written so a reviewer can answer it yes or no.
4. **A side effect commits with the change that causes it** (ADR-0001).
5. **Every workspace request is authorized against the workspace named in its path** (ADR-0002, ADR-0003).
6. **Startup fails loudly; at runtime the service degrades predictably** (ADR-0009, ADR-0020).

## 3. Repository layout

```
Cargo.toml          workspace manifest, beside Cargo.lock
rust-toolchain.toml the pinned toolchain; clippy.toml, rustfmt.toml and deny.toml configure its lints, its formatting and cargo-deny
about.toml          the licenses, and about.hbs the template, that cargo-about writes the crates' license texts in the image from (OPS-23)
justfile            every task, run identically locally and in CI (ADR-0021), with its settings and variables
just/               the tasks the justfile imports, a file for each group that `just` lists (CODE-08)
Dockerfile          the image (OPS-13)
compose.yaml        the services a developer runs locally, and the images of the tools the tasks run
.env.example        the API's settings, each with its type, default and meaning (OPS-02)
crates/
  platform/         shared mechanisms, no product rules
  app/              feature modules, routes, composition root, the binary
  xtask/            the custom CI checks, and the other tasks that `just` runs
migrations/         one ordered directory; each file name names its owning module
.sqlx/              the committed query cache, which builds check the queries against (DATA-14)
openapi.json        the committed contract, which the binary writes (API-17)
deploy/             the configuration of the observability stack and of the reference deployment
docs/
.github/            thin workflows that call `just`, and the configuration of Dependabot
.claude/            Claude Code definitions, including the conformance reviewer
README.md, CLAUDE.md, SECURITY.md, CHANGELOG.md
```

The configuration of the services the API runs beside lives under `deploy/`, so the root holds only what a developer edits day to day.

## 4. Crates

The API has two crates. Cargo forbids `platform` from depending on `app`, so the shared mechanisms can never come to depend on a feature. The workspace's third crate, `xtask`, holds the custom CI checks and the other tasks that `just` runs, such as `just release`, `just deploy`, `just load-test` and `just new-module`, whose templates are in `crates/xtask/templates/`, and neither API crate depends on it.

### `platform`

| Area | What it provides | ADRs |
|---|---|---|
| `config` | Typed configuration loaded once at startup. Values are trimmed, empty means unset, `*_FILE` secret files are supported, and every failure is reported in one format. | ADR-0009, ADR-0026 |
| `db` | One connection pool, the listener beside it, the unit of work, and the `bootstrap` and `migrate` tasks. A unit of work is one transaction, opened by the service, or with the proof that authorizes its route, as `Authorized<P>` on a workspace route, with a writer for jobs and events, and the claim of an idempotency key, whose record commits with it. Every query in it on tenant data filters by tenant itself, but for the reads that DATA-16 exempts. A transaction that runs inside a span, as a request's, has a span of its own there (OBS-06). | ADR-0001, ADR-0004, ADR-0012, ADR-0020, ADR-0024 |
| `jobs` | A durable job queue with retry, backoff and dead letters, which every instance's dispatcher polls, plus a scheduler that runs each periodic job once per interval across the fleet. A job records the user or workspace it was enqueued for, and its handler filters by them. | ADR-0001, ADR-0013 |
| `events` | The event log and the real-time hub. A unit of work publishes events, which take their positions in the log in the order their units of work commit. The hub listens on the listener, and loads each new event once and delivers it to the streams allowed to receive it (SEC-19). It also replays what a reconnecting stream missed, closes streams when an access-change signal arrives, and re-checks every open stream at a configured interval (SEC-06). Each frame type's entry of the OpenAPI document's event catalog is built here, from the frame types that each module registers with its routes, and `http::document` gathers the entries into the catalog, `Frame` (REALTIME-008). | ADR-0001, ADR-0005, ADR-0020 |
| `rate_limit` | The buckets that count requests in windows, in the database every replica shares: the IP and user limits that the request pipeline applies, and the per-action limits a module checks, such as sign-in's. A budget is a bucket that counts a request's bytes in place of the request. | ADR-0011 |
| `http` | The route builders and the OpenAPI document they produce, the middleware stack with trace context, timeouts, load shedding, cross-origin resource sharing (CORS) and the protection against cross-site request forgery (CSRF), extractors (JSON, a keyed route's JSON with its `Idempotency-Key`, a JSON Merge Patch, an update's `If-Match`, path, query), a path's row IDs, the response that answers a resource, with its `Location` and `ETag`, a browser's session cookies, rate limiting, and the API reference that development serves. | ADR-0008, ADR-0010, ADR-0011, ADR-0012, ADR-0020, ADR-0061 |
| `http::download` | The response that serves bytes that never change, such as an export's archive, or a range of them, and the extractor of what a download's request asks of them. | ADR-0126 |
| `http::upload` and `http::files` | The extractor of an upload's bytes, which counts them in its user's budget of a day, with the bound on how many uploads' bodies a replica reads at once (PLATFORM-074), and the name an upload gives. | ADR-0107, ADR-0196 <!-- part: files --> |
| `authn` | Reads a request's access token from the Bearer header, for clients that set their own headers, such as a desktop client, or otherwise from an `HttpOnly` cookie, for browsers. It verifies the token through the `SessionVerifier` that `auth` implements, producing a `Principal`, which it refuses while email is on and the caller's account hasn't proved its address, but on the routes that proving it needs (ADR-0067). | ADR-0018, ADR-0061, ADR-0067 |
| `idempotency` | The `Idempotency-Key` of a keyed route, read as draft-08 of the IETF's draft defines it, with the fingerprint of its request, which a unit of work claims. | ADR-0012 |
| `lists` | A page's `limit` and cursor, a list's `search`, its filters that take several values, and the body of a page, which a route reads from its query and hands its service. | ADR-0008 |
| `authz` | The `Authorized<P>` proof and the `Memberships` type, generic over the `Permission` trait. Producing `Authorized<P>` opens the request's unit of work and asks the `AccessPolicy` that `access` implements inside it. Refusals are reported to the `SecurityEventSink` that `audit` implements. | ADR-0002, ADR-0003, ADR-0006 |
| `authz`, for a superadmin's routes | The `Superadmin` proof, which opening a superadmin's route produces: it opens the request's unit of work and asks, inside it, the `SuperadminPolicy` that `superadmins` implements. A refusal is reported to the same sink. | ADR-0062, ADR-0063 <!-- part: superadmins --> |
| `errors` | Error categories, the `ErrorCode` trait, and the single conversion to an HTTP response. | ADR-0017 |
| `telemetry` | The logging and tracing setup, the export of spans, logs and metrics over the OpenTelemetry Protocol (OTLP), the list of telemetry names, and the metric declarations. | ADR-0010, ADR-0019 |
| `http::batch` and `telemetry::relay` | The extractor of a batch of telemetry, with the bound on how many batches a replica reads at once (PLATFORM-090), and the relay that forwards a batch to the collector's receiver of clients' batches. | ADR-0175, ADR-0176 <!-- part: client_telemetry --> |
| `storage` | The client of the S3-compatible bucket that holds files' bytes, which reads an object, or a range of its bytes, as a stream. | ADR-0001, ADR-0014, ADR-0106, ADR-0112 <!-- part: files --> |
| `signed_urls` | The signed URLs of downloads: a path, the session it acts for and when it stops working, signed with a hash-based message authentication code (HMAC) under `HMAC_KEY`, which a client that can't send a credential with a request, such as an `<img>`, sends in its place. | ADR-0061, ADR-0113 <!-- part: files --> |
| `scanner` | The client of ClamAV's daemon, which scans an upload's bytes for malware. | ADR-0026, ADR-0063, ADR-0107 <!-- part: files --> |
| `mail` | Sending email: `Mail` enqueues a module's rendered email in a unit of work, and the job `platform.send_email` sends it through the SMTP transport, which the email settings configure, with a client span for each send. An email that holds a secret, such as a verification code, is sent at once by the module's own job that makes the secret, so no row keeps it. Each send takes the proof that it may go: that a per-action limit counted the route's action that sends the email, or that a subcommand that an operator runs sends it. Each module's emails, and their templates, live in the module (§5). | ADR-0001, ADR-0009, ADR-0128, ADR-0272 |
| `outbound` | The two HTTP clients of application code: one for URLs from configuration or from the code, such as an OAuth provider's endpoints, and one for URLs supplied by third parties, with protection against server-side request forgery (SSRF). An adapter that reaches one endpoint that configuration names, such as the telemetry's exporters, sends through a client of its own (SEC-10). | ADR-0026 |
| `types` | Shared domain types: `Secret`, `EmailAddress`, `Timestamp`, a resource's `Version`, the ID types, and `one_line`, the normalization of one line of text a user writes, which a module's domain types of such text, such as a name, build on. | ADR-0007, ADR-0025 |
| `clock`, `random` | The injectable clock and the operating system's secure random source (CODE-06). | ADR-0023, ADR-0026 |
| `encryption` | The key ring of `ENCRYPTION_KEYS`, which encrypts with AES-256-GCM each secret that the database holds and the API reads back, such as an authenticator app's, bound to its row (SEC-02). | ADR-0014, ADR-0026 |
| `hashing` | The hashes that stand in for secrets in the database: SHA-256 of a token, and a hash-based message authentication code (HMAC) with SHA-256, under `HMAC_KEY`, of a value short or common enough to guess, such as an email (SEC-03). | ADR-0026, ADR-0032 |
| `blocking` | Runs CPU-heavy work, such as hashing a password, on a blocking thread, inside a span of its own, at most one at once per processor (CODE-05, OBS-06, OPS-07). | ADR-0010, ADR-0081 |
| `personal_data` | The export and erasure contract that modules implement, and the archive of an export, which deflates each document a contract writes. | ADR-0031 |
| `archive` | The layout of a ZIP file from its entries' stored sizes and checksums, which serves any range of it without its entries' bytes. | ADR-0031, ADR-0126 |
| `ranges` | What a download asks of bytes that never change, and what it serves of them: every byte, one range, or none, as the conditions of RFC 9110 decide. A service decides it once it knows the bytes' size, and names no HTTP type. | ADR-0126 |
| `tls` | TLS for the clients that the API builds itself: `rustls` on its ring provider, verifying a server against the operating system's certificates. | ADR-0038 |
| `lifecycle` | Liveness, readiness and bounded graceful shutdown. | ADR-0009, ADR-0020 |

`platform` knows two tenancy keys, a user ID and a workspace ID, because authorization, job scoping and event delivery need them. It holds no rule about memberships, roles or anything else of the product (ARCH-02): the `Memberships` type, and the name of a caller's role that `Authorized<P>` holds, mean what the `AccessPolicy` that `access` implements gives them.

### `app`

```
crates/app/
  src/
    main.rs            the subcommands (§9)
    lib.rs             the crate root: makes public only the composition root's entry points (CODE-15)
    composition/       the composition root: builds every service once at startup and mounts every module's routes, in mod.rs, reads the modules' settings, in config.rs, builds the request pipeline that serves the routes, in pipeline.rs, builds the capabilities, with what they give of other modules, in capabilities.rs, and holds the other subcommands that run the modules' logic: in seed.rs, the entry points of `seed`, and in tasks/, each subcommand that an operator runs against the database, with what it takes, which main.rs takes into its own
                       and in restore_files.rs, `restore-files`, the subcommand that an operator runs against the bucket of files' bytes, with what it takes, which main.rs takes into its own <!-- part: files -->
    modules/           one directory per module (§5)
  templates/           each module's email templates, in a directory named after the module
  tests/               integration tests over HTTP, against the real services, in tests/integration/, end-to-end tests in tests/e2e/, the load tests' scripts in tests/load/, and the test of the panic hook, in a binary of its own
```

## 5. Modules

### What each module owns

| Module | Owns (tables) | Responsible for |
|---|---|---|
| `access` | `workspace_memberships` | Roles, the permission matrix, the permission types used with `Authorized<P>`, and the `AccessPolicy` implementation (ADR-0002). It has no routes of its own. |
| `audit` | `audit_entries`, `audit_entry_clients`, and the view `deletable_audit_entries` | Recording entries inside a unit of work, with each one's client beside it, which deleting the client's user deletes, the read endpoints, the action catalog, retention, and the `SecurityEventSink` implementation that records refused requests (ADR-0006, ADR-0124). |
| `realtime` | none | The endpoint of server-sent events (SSE), the frames it sends, and what the event catalog documents of every frame (REALTIME-008). Delivery, replay and stream closing are handled by `platform::events`, which also builds each frame type's entry of the catalog, and `platform::http::document` gathers the entries into the catalog (ADR-0005). |
| `files` | `workspace_files`, `user_files`, `avatars`, `workspace_pictures`, `exported_files`, `object_deletions` | Upload, list, download and delete of user and workspace files, the types each upload accepts and its scan for malware, public files, signed download URLs, and the deletion of the bytes that no row names, with the images of the avatars that `accounts` sets, and of the workspace pictures that `workspaces` sets (ADR-0117, ADR-0120, ADR-0149). <!-- part: files --> |
| `accounts` | `users`, `exports`, `export_entries`, `export_chunks`, `terms_acceptances` | The profile, account deletion and export, which it orchestrates across modules through the personal data contract (ADR-0016, ADR-0031), and each user's acceptances of the deployment's terms of service (ADR-0267). |
| `auth` | `sessions`, `device_tokens`, `verification_codes`, `identities`, `totp_factors`, `totp_setups`, `recovery_codes`, `sign_in_challenges`, `provider_identities` | Registration, sign-in with a password or OAuth, second factors and the challenges they complete, refresh, sign-out, sessions, password reset and change, email verification and change, identity linking, and re-authentication for sensitive actions. Account deletion is confirmed here, then carried out by `accounts`, and so is the request of an export of the user's data, which `accounts` then builds. One file per OAuth provider in `auth/providers/`. Implements `SessionVerifier`. |
| `workspaces` | `workspaces` | Creating workspaces in each shape (below), updating, transferring and deleting them, and the members endpoints (list, read, change role, remove, leave). |
| `workspaces`, for the setup subcommand | `workspace_setups` | The workspaces that an operator's runs of `setup-workspace` created, or, in development, `seed` through the subcommand's operation, each with the name its run was given, which no later run may use (ADR-0065). <!-- part: workspace_setup --> |
| `invitations` | `invitations` | Invite, list, change an invitation's role, resend, cancel, accept, decline, and expiry. <!-- part: invitations --> |
| `superadmins` | `superadmins` | The deployment's superadmins (ADR-0062): who is one, which its subcommand decides, since no route makes a superadmin, and none ends one but the deletion of their own account, and what authorizes a superadmin's routes: the caller being a superadmin, with a second factor (ADR-0063), never a membership. A superadmin sees every workspace's name, creation time, member count and owner, but not its content, through routes that `workspaces` serves, since it owns what they read; they delete any workspace, transfer any workspace to a member of it other than its owner, and create workspaces, which they then own ([workspace shapes](#workspace-shapes)), each recorded in the superadmin's own log, since deleting a workspace deletes the workspace's log. <!-- part: superadmins --> |
| `client_telemetry` | `telemetry_consents` | The telemetry proxy for clients, and each user's consent to it, which it enforces on the server (ADR-0007, ADR-0122). <!-- part: client_telemetry --> |
| `system` | none | The capabilities endpoint (ADR-0009), and `seed`, which fills a development database with demo accounts and workspaces, as a client of the API's own routes, but for what only an operator does (ADR-0028). The health probes belong to `platform` (§4). |
| `platform` | `events`, `jobs`, `job_schedules`, `rate_limit_buckets`, `idempotency_records` | The mechanisms in §4. |

Table naming follows the data standard.

### Workspace shapes

Data a module adds for its product lives in a workspace, and is reached through `Authorized<P>` (§6). Account data, such as the profile, sessions and the user's own audit log, belongs to the user. A product uses workspaces in one of the shapes below, and the parts of the template that a fork keeps decide which.

<!-- part: invitations -->
- **Teams.** Each user creates as many workspaces as they need, and the people a member invites join one. It keeps users creating workspaces and `invitations`. <!-- part: workspace_creation -->
- **Provisioned organizations.** A superadmin creates a workspace for each organization the deployment serves, and the people a member invites join one. It keeps `superadmins` and `invitations`. <!-- part: superadmins -->
- **One organization.** An operator runs the setup subcommand for each workspace the organization needs, such as one per subsidiary, which creates it for its owner, and, with email on, their account when no account holds their address (§9), and the people a member invites join one. It keeps the setup subcommand and `invitations`. <!-- part: workspace_setup -->
<!-- end part: invitations -->
- **Personal.** The client creates a workspace whenever a signed-in user belongs to none, and nobody joins one. It keeps users creating workspaces. <!-- part: workspace_creation -->

A fork chooses its shape once, when it starts, by keeping the parts it needs with `just keep` (ARCH-07), never through a setting, so it carries no code for a shape it doesn't use. <!-- part: removal -->
A shape is enforced by the routes it removes: a route a fork keeps treats every caller the same, whatever the fork's client offers, and lets a caller do only what their role allows (§6).
A client reads which parts its API keeps from the capabilities (ADR-0118), and offers only what they hold.

<!-- part: workspace_creation -->
In the personal shape, the API has no notion of a personal workspace, and nobody can join the workspace a user creates.
It sets no limit on the workspaces a user creates, in this shape as in any other, so that a user has one is the client's doing (ADR-0153).
The client works in the oldest workspace the user belongs to, so a workspace made outside the client changes nothing the user sees, and it can leave workspaces out of its interface.
After creating one, it lists the user's workspaces again before working in any, so two devices that each found none and each created one both work in the older, and the other stays empty.
The template keeps every part and serves the teams shape. <!-- part: invitations -->
A user who belongs to no workspace is offered to create one.
<!-- end part: workspace_creation -->

Registration creates no workspace (ADR-0016).
An invited user joins only the workspace they were invited to. <!-- part: invitations -->

<!-- part: superadmins -->
A fork may keep `superadmins` in any shape, for seeing and deleting workspaces, and, where people join them, transferring them.
In the provisioned shape, it is the one part that creates them. <!-- part: invitations -->
A superadmin who creates a workspace becomes its owner, and hands it over through the ordinary ownership transfer when asked, to a member who has joined it (ADR-0066, ADR-0159).
They set it up and invite its people first, its next owner among them. <!-- part: invitations -->
They see its content as a member, never as a superadmin, and may leave it once it is handed over.
A workspace that nobody else joins stays the superadmin's own: a transfer makes another of its members the owner, so a superadmin's creation gives someone else a workspace only where people join one.
<!-- end part: superadmins -->

How each part creates a workspace is in the [workspaces spec](spec/workspaces.md#creating-a-workspace).
In every shape, the same authorization and the same tenancy checks guard the data (DATA-16, TEST-08).

<!-- part: workspace_setup -->
Only an operator runs the setup subcommand, which adds no route of its own.
In the one organization shape, a user usually works in one workspace, and a client offers a choice only to a user who belongs to several, such as the owner of two subsidiaries. <!-- part: invitations -->
<!-- end part: workspace_setup -->

### Dependencies

An arrow means "uses the public API of".

```mermaid
flowchart TD
  workspaces --> access & accounts & auth & audit
  %% part: files
  workspaces --> files
  %% end part: files
  %% part: invitations
  invitations --> access & accounts & workspaces & audit
  %% end part: invitations
  auth --> accounts & audit
  accounts --> access & audit
  %% part: files
  accounts --> files
  files --> access & audit
  %% end part: files
  audit --> access
  %% part: superadmins
  superadmins --> accounts & auth & audit
  %% end part: superadmins
  %% part: client_telemetry
  client_telemetry --> audit
  %% end part: client_telemetry
```

`access`, `realtime` and `system` depend on no other module.

The edges above are the only ones allowed, and the graph stays acyclic (ARCH-05). A module is used only through what its `mod.rs` exports (ARCH-04), and its SQL reads and writes only the tables it owns (ARCH-06). When a module needs another module's data, it calls a batch read in that module's API, such as `accounts::profiles(ids)`. An operation that spans modules passes one `&mut UnitOfWork` through every call, so all of it commits or none of it does (ARCH-11).

`platform` calls into `app` only through traits that a module implements. Some define a behavior that many types share, such as `ErrorCode`, `Permission` and `Job`, which a queued job's payload implements (ARCH-13). The others, below, invert a dependency that the crates forbid, and those that a module implements for the whole API, the composition root registers (ARCH-12, ARCH-13):
- `SessionVerifier`, implemented by `auth`, verifies credentials for `platform::authn`.
- `AccessPolicy`, implemented by `access`, makes authorization decisions for `platform::authz`.
- `SecurityEventSink`, implemented by `audit`, records refused requests that `platform::authz` reports.
- The personal data contract is implemented by every module that stores personal data. It lets `accounts` export or delete an account without depending on every module.
- `SuperadminPolicy`, implemented by `superadmins`, decides whether a caller is a superadmin for `platform::authz`. <!-- part: superadmins -->

The other is `ExportStore`, which `accounts` implements, and hands with each export to the `personal_data::ExportArchive` that writes its archive, rather than registering it, since what it stores is that one export's (the [accounts spec](spec/accounts.md#exporting)).

### Inside a module

Every module uses the same file names, and only the files it needs (ARCH-03):

```
modules/workspaces/
  mod.rs             public API: what other modules may use, plus routes()
  routes.rs          handlers and route table: extract, authorize, call the service, shape the response
  service.rs         business rules, and the commit that ends the unit of work
  repo.rs            SQL only (private)
  model.rs           domain types
  error.rs           the module's error enum (ADR-0017)
  events.rs          events it publishes
  audit.rs           audit actions it records, the kinds of resource they happen to, and their details
  jobs.rs            background jobs it declares (ADR-0013), and a periodic job's queries (ARCH-10)
  emails.rs          emails it sends, rendered from its templates in templates/workspaces/ (ADR-0001)
  metrics.rs         metrics it declares (ADR-0019)
  personal_data.rs   its export and erasure contract (ADR-0031)
```

Three modules have one extra entry each: `access/permissions.rs` holds the permission matrix, `auth/providers/` holds one file per OAuth provider together with their registry, in `mod.rs`, `clients.rs` and `exchange.rs`, and the tests' stand-in providers, and `system/seed/` holds `seed`, a client of the API's routes, which names HTTP types as a service may not ([system spec](spec/system.md#seed)).
The registry of `auth/providers/` also says where each provider's users' pictures come from, in `pictures.rs`. <!-- part: files -->

The layers have strict jobs (ARCH-08 to ARCH-10):
- **Handlers** contain no SQL and no business rules.
- **Services** contain no HTTP types.
- **Repositories** contain no rules.

A module's personal data contract, in its `personal_data.rs`, is a service of its own: it applies the module's rules to a user's rows, through its repository or its `service.rs`, as a service does, adding them to the archive of their export, and erasing them once their account is deleted (ADR-0031).

A module splits a file into a directory with the same name, such as `service/`, once the file outgrows its limit, and earlier where what it holds reads better apart (ARCH-03, CODE-08).
It splits one too when a part of the template adds routes of its own to the module, whose handlers, service functions and queries the part then owns in files of their own (ADR-0119). <!-- part: removal -->

A trait that abstracts a dependency either inverts a dependency the crate or module graph forbids, as the traits above do, or covers an external system with more than one implementation, such as the clock (ARCH-13). Nothing gets a trait just so it can be mocked, because tests run against the real database (ADR-0023).

## 6. Request lifecycle

```mermaid
sequenceDiagram
  participant C as Client
  participant P as platform middleware
  participant H as Module handler
  participant S as Module service
  participant DB as PostgreSQL
  C->>P: request
  P->>P: security headers, trace context, request log,<br/>CORS, panics, client, load shedding, IP rate limit, cross-site check,<br/>the check of a caller who is gone
  P->>H: routed request
  H->>H: timeout, body limit, query check, Principal (authn),<br/>user rate limit, idempotency key, parse to domain types
  H->>DB: on a workspace route without a per-action limit, BEGIN and authorize (authz)
  %% part: superadmins
  H->>DB: on a superadmin's route without a per-action limit, BEGIN and authorize (authz)
  %% end part: superadmins
  H->>S: call with domain types, and the unit of work where the handler began it
  %% part: files
  S->>DB: on a workspace's upload route, whose handler authorized in a transaction<br/>that wrote nothing, BEGIN and authorize again once the bytes are stored
  %% end part: files
  %% part: superadmins
  S->>DB: on a superadmin's route with a per-action limit, once it has counted,<br/>BEGIN and authorize (authz)
  %% end part: superadmins
  S->>DB: on every other route, once any per-action limit has counted, BEGIN,<br/>and on a workspace route authorize (authz)
  S->>DB: domain writes + audit entries + events + jobs
  S->>DB: COMMIT
  DB-->>P: NOTIFY (events)
  S-->>H: result or module error
  H-->>C: response, or RFC 9457 problem with trace_id
```

1. **Caddy** terminates TLS, opens the request's trace, and forwards the request to a replica whose readiness check passes. While none passes, Caddy answers itself, with the 503 problem `request.unavailable` (OPS-05, ADR-0053).
2. **Platform middleware**, outermost first. The security headers wrap every response that the router answers (SEC-12). The health probes are answered inside them, before the rest of the stack (OPS-05):
   - the security headers
   - trace context: the request's server span, and the trace-ID response header (ADR-0010)
   - the request log: one line when the request completes, or as it ends before any response, and the error line of a 5xx (OBS-03, ERR-10)
   - CORS for the listed web origins (ADR-0061)
   - panic catching (ERR-12)
   - the client: its IP, from the trusted proxies' header, and its user agent (PLATFORM-053)
   - concurrency limit with load shedding (ADR-0020)
   - pre-authentication IP rate limit (ADR-0011)
   - the cross-site check (ADR-0061)
   - the check of a caller whose session ended while the request ran, which answers 401 where a foreign key failed the request (PLATFORM-097)
3. **The route** prepares the request, in this order:
   - Its route group's timeout and body size limit apply (OPS-07, API-08).
   - Query parameters that the route's documentation doesn't list are refused (API-09).
   - `Principal` authenticates the caller, by the Bearer header or a browser's cookie (ADR-0018, ADR-0061).
     On a download route, the signed URL its query holds authenticates it in place of either (ADR-0113). <!-- part: files -->
   - The per-user rate limit, in a statement that commits by itself, outside any transaction, then, while email is on, the refusal of a caller whose account hasn't proved its email address, but on a route that proving it needs (ADR-0067), then, while the deployment requires a second factor, the refusal of a caller whose account has none, but on a route that proving the address or setting the factor up needs (ADR-0133). Then the `Idempotency-Key` of a keyed `POST`, which the unit of work claims as its first statement, after the authorization that opens a workspace route's, so the key's record commits or rolls back with the operation (ADR-0012).
   - The body is parsed into request types, then domain types (ADR-0025).
   - On an upload route, whose group has a timeout and no body limit of its own, the order differs: once `Upload` has checked a `POST`'s `Idempotency-Key`, then the body's media type, without reading the body, the handler refuses a declared length over its module's limit, then, on a workspace's, checks that the caller may upload, through `Authorize::check`, in a short transaction that writes nothing, and only then reads the body, through `Upload`, in one of the replica's turns, before its service opens the unit of work, which on a workspace's authorizes the caller again (PLATFORM-073, PLATFORM-074). <!-- part: files -->
   - On a route that takes a batch of telemetry, whose group has a timeout and no body limit of its own, the handler reads the body through `Batch`, in one of the replica's turns, up to its module's limit, and parses none of it into request types: the service takes its bytes (PLATFORM-090). <!-- part: client_telemetry -->
   - The unit of work opens last, so no transaction waits on a slow client, and no request holds a pooled connection while it waits for a second one. On workspace routes, opening it produces `Authorized<P>`: inside the unit of work, the caller's membership in the workspace from the path is loaded and permission `P` checked (ADR-0002, ADR-0003). A missing membership is a 404, so the response never reveals whether the workspace exists.
     On a superadmin's route, opening it produces `Superadmin`: inside the unit of work, the caller is read to be a superadmin, with a second factor (ADR-0062, ADR-0063), and a keyed route claims its key as its first statement after that. On one with a per-action limit, the handler hands the service its `AuthorizeSuperadmin`, which the service opens once the limit has counted (WORKSPACES-035). <!-- part: superadmins -->
     On other routes, and on a workspace route with a per-action limit, whose handler hands the service its `Authorize<P>`, the service opens it, once any per-action limit it checks has counted, such as the sign-in's (AUTH-006), after a read, in a transaction of its own that writes nothing, of what decides which limit counts, such as the sign-in's device token (ARCH-11).
4. **The handler** calls the service with domain types only.
5. **The service** performs its writes in its unit of work, and in the same transaction records audit entries, publishes events and enqueues jobs (ADR-0001, ADR-0006): DATA-22 says which changes it records, and API-21 which it publishes. For a request with an `Idempotency-Key`, the same transaction stores the operation's result under the key (API-12). Then it commits.
6. **The response.** The handler maps the result to the response. A module error goes through the single conversion to an RFC 9457 problem that carries the trace ID (ADR-0017).
7. **After the commit**, the background work picks up what committed:
   - Postgres notifies each instance's hub, which loads a new event once and delivers it to the streams allowed to see it, and closes the streams that an access change affects (ADR-0005, ADR-0020, ADR-0035).
   - A job dispatcher, which polls the queue every second, claims each new job.

Nothing runs after the response except background work driven by committed rows.

## 7. Data and consistency

- **Database roles:**
  - `owner` runs migrations and owns the tables. It is never used at runtime.
  - `app` serves every request and runs every job. It can read and change data, but not the schema, and it is never a superuser (DATA-12, DATA-13).
- **Tenancy is enforced by the application (ADR-0004).** There is no row-level security. Every query on tenant data filters by tenant itself, workspace data by the workspace ID from `Authorized<P>` or a job's recorded scope, and user data by the caller's ID, but for the reads that DATA-16 exempts. Three things keep that true:
  - Repository functions for workspace data take the workspace ID as a parameter.
  - A CI check fails a query on a workspace table that doesn't filter by `workspace_id`, or by `user_id` on a table that also has one, or by the address of a table whose rows are addressed to a user, unless a function that the check lists holds it: a cross-tenant job's, or one of the reads that DATA-16 exempts, as DATA-16's Check says.
  - A generated test sends each workspace route that addresses a row by ID the ID of a row in another workspace the caller belongs to (TEST-08).
- **No business logic lives in SQL**, and there are no stored procedures or `SECURITY DEFINER` functions (DATA-07).
- **What the role can't protect against.** A compromised API process can read and change anything `app` can. The defenses for that case are:
  - The database is not reachable from outside the private network.
  - Roles have least privilege: no data definition language (DDL) statements, no superuser, no other schemas.
  - Secrets are handled under ADR-0026.
  - The audit log and backups support detection and recovery (ADR-0006, ADR-0030).
- **Conventions (ADR-0024):**
  - UUIDv7 IDs from `uuidv7()`.
  - Timestamps from the database's clock (DATA-03).
  - SQL checked at compile time with `sqlx::query!` and a committed offline cache.
  - `ETag` and `If-Match` on editable resources.
  - Hard deletes, with cascades declared in the schema.
- **Side-effect tables.** A unit of work writes to the module's own tables, `audit_entries` and `audit_entry_clients` (owned by `audit`), and `events`, `jobs` and, for a keyed request, `idempotency_records` (owned by `platform`). After the commit:
  - Events reach every authorized stream, in the order their units of work committed, and a stream that reconnects replays what it missed.
  - Jobs run at least once, with retry and backoff, and land in a dead-letter state after the last attempt, or at once after a failure that every attempt would meet (PLATFORM-014). Every job handler is idempotent, but for an effect outside the API that a run can't take back, such as an email, whose spec states what a repeat causes (OPS-09).
- **Migrations** are forward-only and follow expand and contract, so the previous release keeps working during a rolling deploy (ADR-0015). They live in one ordered directory, and each file's name names its owning module (DATA-09).

## 8. Cross-cutting mechanisms

Each of these has a standard in `docs/standards/` with numbered rules. This is the one-paragraph version.

- **Errors (ADR-0017).** Each module has its own error enum. Every variant of an error that a route can answer declares a stable code and a category, and the category alone sets the HTTP status. Infrastructure errors never leave their adapter. An error is logged once, where it is handled.
- **Validation (ADR-0025).** Request types reject unknown fields and convert at the boundary into domain types that can only hold valid values. Code past the boundary accepts only those types.
- **Authentication (ADR-0005, ADR-0018, ADR-0061, ADR-0063, ADR-0067).** Sessions slide on refresh but have an absolute maximum lifetime. Desktop and web clients are both supported: credentials arrive in the Bearer header from a client that sets its own headers, or in an `HttpOnly` cookie from a browser, whose requests CSRF protection guards, from the origins that the CORS allowlist names. With email on, an account proves its address before the API serves it anything else.
  A download also takes a URL signed for a session, whose user it authorizes as any caller's (ADR-0113). <!-- part: files -->
  Every user may add a second factor, an authenticator app with recovery codes; a deployment may require one of every user.
  Every superadmin must have one. <!-- part: superadmins -->
  Revoking a session closes its streams.
- **Authorization (ADR-0002).** One permission matrix, in `access/permissions.rs`, maps roles to permissions. Every workspace route declares its permission in its type. Role rank limits who may change whom. A workspace tells its caller the permissions that their role holds in it, and `openapi.json` names each workspace route's, so no client holds the matrix (ADR-0171).
  A superadmin's route is authorized by the caller being a superadmin instead, and reads no workspace's content (ADR-0062). <!-- part: superadmins -->
- **Observability (ADR-0010, ADR-0019).** Every response that the router answers, except the health probes, carries a trace ID that leads to its logs, and to its trace whenever the request ended in an error, but for a failure that came after the collector's wait (OBS-08). Metrics are declared in code. The metric catalog is generated from the declarations, and CI checks the dashboards and alerts against it.
- **Configuration (ADR-0009).** Strict and typed, with no defaults that are unsafe in production. A disabled feature answers 503 and is advertised by the capabilities endpoint.
- **Background jobs (ADR-0013).** Declared in one registry. A queued job runs at least once, on whichever instance claims it, with retries and a dead-letter state; a periodic job runs once per interval across the fleet. Each run holds a lease that a heartbeat renews, and shutdown is bounded.
- **Personal data (ADR-0031).** Every module that stores personal data implements export and erasure. CI fails if any column referencing a user isn't covered by a contract.
- **Security (ADR-0026).** The bar is the one that [the security rules](standards/security.md) state, from the Application Security Verification Standard (ASVS) of the Open Worldwide Application Security Project (OWASP) (ADR-0063). The [threat model](operations/threat-model.md) maps each mitigation to a rule ID.

## 9. Runtime topology

- **The binary** has these subcommands:
  - `bootstrap` creates the database roles and their grants, with an administrator connection. Running it again keeps the roles and grants, and sets each role's password to the one in its URL (PLATFORM-002).
  - `serve` binds one HTTP port and runs the HTTP server, the real-time hub, the job dispatcher and the scheduler.
  - `migrate` is the one-shot migration step.
  - `seed` fills a development database with demo accounts and workspaces, through the API's own routes, as a client would, and refuses in any other environment ([system spec](spec/system.md#seed)).
    The one workspace that it sets up as an operator does, it sets up through the operation that `setup-workspace` runs. <!-- part: workspace_setup -->
    The one account that it makes a superadmin, as an operator does, it makes one through the operation that `superadmin add` runs. <!-- part: superadmins -->
  - `remove-second-factor` removes the authenticator app of the account that holds an address, for a user who lost it and their recovery codes, once the operator has checked that the person owns the account (ADR-0135). `just` runs it, on a deployment's server over Secure Shell (SSH), with the image of the color that serves, in a service of its own that passes it only the settings it reads (OPS-02) ([auth spec](spec/auth.md#second-factors)).
  - `end-sessions` ends every session of the account that holds an address, or, with `--all`, of every account, which no route does. `just` runs it as it runs `remove-second-factor` ([auth spec](spec/auth.md#a-users-sessions)).
  - `delete-account` deletes the account that holds an address, as the account's own deletion does, which no route does for anyone but the account's user, for a request to erase it, once the operator has checked that the person who asks owns the address (ADR-0271). Given the address alone it shows what it would delete, and given `--confirm` too it deletes. `just` runs it as it runs `remove-second-factor` ([accounts spec](spec/accounts.md#the-operators-deletion)).
  - `superadmin` makes the account that holds an address a superadmin, which no route does, or ends its being one (ADR-0062), and lists the deployment's superadmins (ADR-0157). `just` runs it as it runs `remove-second-factor`, so only someone who reaches the server changes who is a superadmin ([superadmins spec](spec/superadmins.md#the-subcommand)). <!-- part: superadmins -->
  - `setup-workspace`, the setup subcommand, creates a workspace for its owner, each time an operator runs it, with their account when, with email on, no account holds their address (§5, "Workspace shapes", ADR-0065). `just` runs it as it runs `remove-second-factor` ([workspaces spec](spec/workspaces.md#the-setup-subcommand)). <!-- part: workspace_setup -->
  - `restore-files` writes again the bytes that were deleted or replaced in the files bucket since a moment, from the versions that the bucket keeps (ADR-0202). It reaches the bucket alone, and `just` runs it as it runs `remove-second-factor`, with the bucket's settings in the place of the database's and the email's ([files spec](spec/files.md#restoring-bytes)). <!-- part: files -->
  - `openapi` writes the contract, `openapi.json`, which a test compares with the committed one (API-17).
  - `health` asks the instance whether it is ready, for the image's health check (PLATFORM-063).
- **The single-host reference deployment** runs on one Linux server, in Docker Compose (ADR-0015, ADR-0020, ADR-0045):
  - Caddy terminates TLS for the API's address and Grafana's, with certificates it obtains through the Automatic Certificate Management Environment (ACME), and sets HTTP Strict Transport Security (HSTS) (SEC-12). It sets `X-Forwarded-For` from the connection, or keeps the one a configured trusted proxy sends, such as a content delivery network in front of the server, and the replicas take the header from it alone, on a network that only Caddy and they join (SEC-13). It balances requests across the replicas its own health checks find ready (OPS-05).
  - The API runs in two colors, blue and green, of N replicas each, every replica with the deployment's limits on CPU and memory. Caddy names every replica of both colors and checks each one's readiness, so a replica that isn't running fails its check and gets no request. Between deploys, one color runs.
  - The scanner, ClamAV's daemon beside the updater of its signatures, runs once, from ClamAV's own image, and only the replicas reach it ([deploy.md](operations/deploy.md#the-scanner)). <!-- part: files -->
  - The bundled Postgres runs from an image that the pipeline builds beside the API's: the official image with pgBackRest (ADR-0044). Only the deployment's private network reaches it. It archives its write-ahead log continuously, and takes scheduled base backups, encrypted, to an S3-compatible bucket off the server (OPS-15).
  - Telemetry goes where ADR-0042 says, below.
  - The database and telemetry are each bundled or a provider's, and one setting of the deployment chooses which, with no file to edit: the deployment then runs only the services that choice needs. For the API, a choice changes only the addresses and the credentials that its settings hold. The database is the bundled Postgres, or a managed one, whose provider then gives the point-in-time recovery (OPS-15). Telemetry goes to the self-hosted stack or to a managed backend (ADR-0042). The backups go to a bucket that a provider holds off the server, at any provider that speaks S3, with no setting that bundles one (ADR-0044): a bucket on the server would lose what it holds with the server, so it would need a backup off the server of its own.
    Files' bytes go to such a bucket too, in every deployment. <!-- part: files -->
- **A deploy** switches the API from one color to the other with no downtime, and rolls back when a new replica doesn't become ready (OPS-14). `just deploy` copies the deployment's files from the release's tag to the server, and the release's `deploy.sh` does the rest there, with the release's images, which it verifies and pulls by digest, as [deploy.md](operations/deploy.md#deploying-a-release) says step by step. Migrations follow expand and contract, so both colors work during the switch (DATA-10).
- **Telemetry in a deployment** goes to one of two places (ADR-0042):
  - The self-hosted stack, the default. Grafana answers on an HTTPS address of its own behind Caddy, and every viewer signs in; nobody views it anonymously.
  - A managed backend that accepts OTLP, such as Grafana Cloud, instead of Prometheus, Loki, Tempo, Grafana and Alertmanager. The collector still runs beside the API, keeps its receivers and processors, tail sampling among them (OBS-08), and holds the backend's credentials. It exports to the backend, and does there what the stack's Prometheus does: it scrapes its own metrics, and turns resource attributes into labels. The API's configuration is the same. Grafana Cloud is the worked example, into which the dashboards and the rules are imported. With another vendor, the telemetry arrives the same way, and a fork rebuilds the dashboards and alerts in the vendor's tools.
- **Scaling out** means adding replicas. An instance opens at most its pool's size plus the listener, and logs that number when it starts. While a deploy runs, both colors do, and a deploy refuses replicas whose connections wouldn't fit within Postgres's, as [deploy.md](operations/deploy.md#scaling) works out (OPS-18). The listener needs a direct connection, which rules out PgBouncer in transaction mode. Under load, each replica sheds requests with 503 and `Retry-After` instead of queuing without bound (ADR-0020).
- **Multiple hosts.** The image and its environment contract don't depend on a platform. [deploy.md](operations/deploy.md#on-another-platform) states what any platform must provide, such as Postgres that the replicas share, with point-in-time recovery, on a server that holds no other deployment's database, readiness checks that stop traffic before an instance drains, a grace period longer than its shutdown, and TLS and encryption at rest (OPS-17).
  With `files`, it also needs a bucket for files' bytes, and a malware scanner that only a private network reaches. <!-- part: files -->

## 10. Technology

| Concern | Choice | Why |
|---|---|---|
| Language | Rust, edition 2024, toolchain pinned in `rust-toolchain.toml` | Every machine and CI job builds with the same compiler |
| Async runtime | `tokio` | The ecosystem standard |
| HTTP | `axum` | Extractors carry `Principal` and `Authorized<P>` as types |
| Database | `sqlx` with `query!` macros | Queries are checked against the schema at compile time (ADR-0024) |
| Serialization | `serde`, `serde_json` | The ecosystem standard |
| Errors | `thiserror` in modules | One enum per module (ADR-0017) |
| Logging | `tracing`, `tracing-subscriber`, with `json-subscriber` for JSON lines and `tracing-appender` for the logging thread | The ecosystem standard; `json-subscriber` puts the trace context and the service's fields at the top level of a line (OBS-02, OBS-05) |
| Trace context | `opentelemetry`, `opentelemetry_sdk`, `tracing-opentelemetry` | The standard bridge from `tracing` spans to OpenTelemetry (ADR-0010, ADR-0019) |
| Telemetry names | `opentelemetry-semantic-conventions` | The conventions' names, checked at compile time (OBS-05) |
| Email | `lettre` over SMTP, with `rustls` on `ring`, and `askama` templates; Mailpit catches development email (ADR-0028) | Async SMTP with pooled connections and the system's certificates (SEC-16, ADR-0038); templates checked against their values at compile time, with HTML escaped ([platform spec](spec/platform.md#sending-email)) |
| Telemetry export | `opentelemetry-otlp` over HTTP with protobuf bodies, through a blocking `reqwest` client on `rustls` with its ring provider, and `opentelemetry-appender-tracing` for log records | The protocol's default transport; the client runs on a thread of its own, so an export never needs the async runtime (ADR-0010, ADR-0019) |
| Outbound HTTP | The two clients of `platform::outbound`: each an async `reqwest` client on `rustls` with its ring provider, trusting the operating system's certificates | The client that the telemetry exporters already bring, so no other HTTP stack joins the build (SEC-10, SEC-16) |
| Observability stack | the OpenTelemetry Collector's contrib distribution, Prometheus, Loki, Tempo, Grafana and Alertmanager | ADR-0019's stack, configured once under `deploy/observability/` for development and production |
| Auto-reload | watchexec | `just dev` restarts the API when its code changes, on Windows, macOS and Linux (ADR-0028) |
| Encryption of secrets | `aes-gcm`, for the AES-256-GCM that SEC-02 requires | The RustCrypto implementation, in pure Rust, which SEC-16 names |
| Second factors | `totp-rs`, for the one-time passwords of RFC 6238, on RustCrypto's `hmac` and `sha1`; `data-encoding` for an app's secret in base32, and `percent-encoding` for its uniform resource identifier (URI) | The construction that SEC-16 lets a vetted crate build, with no default features; the encodings, of crates the workspace already holds through others |
| Password hashing | `argon2`, for the Argon2id that SEC-04 requires | The RustCrypto implementation, in pure Rust, which reads and writes the hashes in the string format of the Password Hashing Competition (PHC) (AUTH-014) |
| Middleware | `tower`, `tower-http` | The concurrency limit, load shedding, timeouts, panic catching and headers that axum is built to use |
| OpenAPI | `utoipa`, `utoipa-axum` | The document comes from the handlers' own annotations, and a route is registered with its documentation (API-14, API-17) |
| API reference | Swagger UI, from the jsDelivr content delivery network, which the API serves in development only (ADR-0028) | The most widely used reference for OpenAPI documents, under Apache-2.0; on the API's own origin, its requests carry the session's cookies, and it needs no copy in the repository or the image (PLATFORM-052) |
| Command line | `clap` | The binary's subcommands (ARCH-14) |
| Container image | BuildKit, through `docker buildx`; zig, through cargo-zigbuild, which compiles both platforms' static binaries against musl on one machine; cargo-chef; cargo-auditable; cargo-about; distroless's static base (ADR-0043, ADR-0277) | One build gives both platforms' images, the compiled dependencies stay cached, the scans and the software bill of materials (SBOM) see the binary's crates, the image holds their license texts, and the base has no shell, package manager or C library (OPS-12, OPS-13, OPS-23) |
| Allocator of the image's binary | `mimalloc`, for the musl targets only | Under musl's own allocator, a replica's memory grows with every request it serves, until the container's memory limit kills it; under mimalloc it stays flat (OPS-16) |
| Reverse proxy and TLS | Caddy | It obtains and renews certificates through the ACME protocol on its own, and checks the replicas' readiness before it sends them requests (OPS-14, OPS-17) |
| Deployment | Docker Compose on one server, set up by `deploy/server-setup.sh` and driven by `deploy/deploy.sh`, scripts for any shell of the Portable Operating System Interface (POSIX), which the tasks of `just`'s `server` group, such as `just deploy`, run over Secure Shell (SSH) from a developer's machine (OPS-19) | The server needs only Docker, which the setup installs; the release's files and its signed images are all a deploy takes, with no agent and no checkout on the server (ADR-0045, ADR-0051) |
| Load testing | k6 | Constant-arrival-rate scenarios measure the rate a replica serves within the latency objective (OPS-16) |
| Malware scanning | ClamAV's daemon, `clamd`, from ClamAV's own Debian image, which serves amd64 and arm64, beside `freshclam` for its signatures in the reference deployment; with one signature of the repository's own, for the test file of the European Institute for Computer Antivirus Research (EICAR), in development and the tests; reached through a client of `platform`'s own over TCP | The open-source scanner that the antivirus signatures ASVS 5.4.3 asks for come with, updated several times a day; its protocol is a few lines, which a client written here bounds by the clock and counts ([platform spec](spec/platform.md#scanner)) <!-- part: files --> |
| Object storage | A client of `platform`'s own: `rusty-s3`, which signs each request of S3's protocol as a URL with RustCrypto's `hmac` and `sha2`, and reads a listing, `instant-xml`, which reads a listing of the versions that a bucket keeps, and a `reqwest` client on `rustls` with its ring provider, which sends each request; SeaweedFS in development and the tests (ADR-0028) | The five calls that the replicas make of a bucket, a write, a read, a read of an object's size, a deletion and a listing, and the two more of the operator's `restore-files`, a listing of versions and a read of one, with every wait on the API's clock; SeaweedFS serves S3 in one container, without credentials in development and the integration tests, and, as the end-to-end tests' stand-in for a provider's buckets, to the requests that its key pairs sign ([platform spec](spec/platform.md#storage), ADR-0197) <!-- part: files --> |
| Archives | `flate2`, on `miniz_oxide`, and `crc32fast`; a ZIP layout of `platform`'s own | The deflate of Rust's ecosystem, in Rust alone, and the checksum with the processor's instructions; no crate lays out an archive without its entries' bytes, or serves a range of one ([platform spec](spec/platform.md#archives)) |
| Backups | pgBackRest, in the reference deployment's image of the official Postgres | Continuous archiving of the write-ahead log, and point-in-time recovery from an S3-compatible bucket, encrypted, with retention (ADR-0044) |
| Image scan | Grype | It reads both the base's packages and the crates the binary records (SEC-15) |
| Shell linting | shellcheck | The standard linter for shell, run on the recipes of the justfile and the files it imports, and the deployment's scripts (CODE-07) |
| Registry and signing | crane, and cosign with keyless signing | crane copies and tags an image without changing its digest, so promoting it never rewrites it (OPS-12) |
| Dependency updates | Dependabot | It reads the crates, the actions, the images of both Dockerfiles and of every Compose file, and the toolchain, and needs no app installed (OPS-11) |

The decided parts of the stack are decisions with recorded reasons: OpenTelemetry and the Grafana stack (ADR-0010, ADR-0019), GitHub Actions and `just` (ADR-0021), and Postgres as the only shared state (ADR-0020).

Validation uses the domain types (ADR-0025), not a validation crate. Async traits are native wherever no trait object is needed.

Exact versions are pinned in `Cargo.lock`.

## 11. Glossary

Each concept has one name, used the same way in code, SQL, the API and the docs (CODE-11).

| Term | Meaning |
|---|---|
| User | A person with an account. Owns their profile, sessions and identities, and the data they keep apart from any workspace. |
| Identity | One way a user signs in: a password, or a linked OAuth provider account. A user who registered has one or more. |
| Issuer | The URL by which an OAuth provider that follows OpenID Connect names itself. The provider serves its discovery document, which lists the addresses of its endpoints, at `/.well-known/openid-configuration` under it. |
| Session | One signed-in device or client, holding an access token and a refresh token. |
| Response | The final response to a request, which holds its status, its headers and its body. What a statement says that every response carries is said of these: the interim `100 Continue` that the HTTP server writes, with no header, before a handler reads the body of a request that sent `Expect: 100-continue`, is no response in that sense (RFC 9110, §15.2). |
| Client | An application through which a user calls the API, such as a desktop client, or one that runs in a browser. Three other things take the word, with the words that tell which is meant: a provider's client is the registration by which an OAuth provider knows the deployment, with the client ID that the provider issued and the redirect URIs that it lists (AUTH-081), and a request's client is the address and the user agent that sent the request, as `platform::types::Client` and an audit entry's `client` hold them (PLATFORM-053, AUDIT-003). The third, a client of another system, such as an HTTP client, is what the API builds to send its own requests there, as are the configured client and the untrusted client of `platform::outbound` (SEC-10). |
| Device token | A token that a registration or a sign-in gives the device, for the account's email, so that the device's next sign-in to that account counts only in a limit of its own, which no attempt from elsewhere fills (AUTH-019). |
| Second factor | A way of proving who one is beside the password: an authenticator app, with recovery codes (ADR-0134). |
| Authenticator app | A second factor whose codes are the time-based one-time passwords (TOTP) of RFC 6238, which the API and the database call `totp`, as in `/v1/users/me/second-factors/totp` and `totp_factors`. |
| Recovery code | One of ten codes, each of which stands in once for an authenticator app's code (AUTH-062). |
| Challenge | What a sign-in by a password that matched, or through a provider, answers for an account with an authenticator app: a token that the app's code, or a recovery code, completes into a session (AUTH-058). |
| Principal | The authenticated caller of a request, produced by `platform::authn` (ADR-0018). |
| Workspace | A space whose members share its data (§5). Owns the data its members share, and its audit log. |
| Part | A piece of the template that a product can do without, such as a module, a sign-in provider or a way of creating workspaces, with everything that exists only for it. A fork keeps it or leaves it out when it starts (§5). |
| Workspace shape | How a product uses workspaces: who creates them and who joins them, which the parts of the template that a fork keeps decide (§5). |
| Membership | A user's place in a workspace, with exactly one role. Owned by `access`. |
| Owner | The one role per workspace that can transfer or delete it. Other owners take the word, with the words that tell which is meant. An account's or an address's owner is the person who holds it. The repository's owner decides what the API guarantees ([Changing a rule](standards/README.md#changing-a-rule)), and `CLAUDE.md` and the skills in `.claude/skills/` call them the owner. The database role `owner` runs migrations and owns the tables (DATA-12). The owner of a database or a schema in Postgres is the role that owns it, as the database's owner owns the schema `public`, and the owner of a file on a server is the user that owns it, as the deployment's owner owns its directory. |
| Superadmin | A user whom the deployment's operator made one through `just`, who sees every workspace without being a member, but not its content, deletes any workspace, transfers any workspace to a member of it other than its owner, and creates workspaces, which they then own (§5, ADR-0062, ADR-0270). Not a role: roles belong to memberships. <!-- part: superadmins --> |
| Role | A named set of permissions, defined in code in `access` (ADR-0002). A database role is instead one of Postgres's, such as `owner` and `app`, which `bootstrap` creates (DATA-12). |
| Permission | One thing a role allows on a workspace resource, such as `members.update`. |
| Invitation | An offer to join a workspace with a role, sent to an email address. <!-- part: invitations --> |
| Unit of work | One database transaction, opened by the service, or with the proof that authorizes its route, as `Authorized<P>` on a workspace route, with its side effects: audit entries, events and jobs (ADR-0001). |
| Job | Durable background work, delivered at least once (ADR-0013). |
| Migration | One forward-only change to the schema, in a file of `migrations/`, applied by `migrate` (DATA-09). |
| Operator | The person who sets up and runs a deployment: they run the tasks that reach its server, such as `just deploy`, and the binary's subcommands that no route offers, such as `remove-second-factor` (§9). |
| Replica | One running instance of the API: in the reference deployment, a container of the release's image. |
| Color | One of the two sets of replicas of the reference deployment, blue and green: one serves, and a deploy starts the other before it stops the first (§9). |
| Startup | What a subcommand does before it serves: reading the configuration and running its checks. For a one-shot subcommand, such as `migrate`, its whole run. A startup failure ends the process (OPS-03). |
| Event | A record of a change, named `<resource>.<verb>`, such as `member.removed`, its name, which its frame's `event` carries (API-19), delivered to clients over SSE and replayable after a reconnect (ADR-0005). |
| Stream | One client's open SSE connection. |
| Frame type | What one frame of a stream is, which its `event` names: an event's name, or one of the frames the stream sends of its own, such as `stream.closed`; the event catalog documents each one (API-19, REALTIME-008). |
| Listener | The instance's own connection to the database, outside its pool, on which the hub listens for what commits and readiness checks the database (OPS-05, OPS-18). |
| Turn | A caller's place among those that take one thing one after another, named with what they take turns at: a user's turn is the lock on the user's row, which the changes of their account take (DATA-20); a turn at hashing is one of the Workers'; a turn at reading a body that no route group's limit bounds is one of its replica's, which reads only so many at once; and the heavy turn of the end-to-end tests is one that a single deployment holds at a time (TEST-06). |
| Workers | The turns of an instance's CPU-heavy work, such as a password's hash: one per processor it may use, each held by one caller at once, whose works run in it one after another, which `platform::blocking::Workers` hands out (PLATFORM-060). |
| Bucket | What a rate limit counts requests in, for a window, in the database that every replica shares: the IP limit's, the user limit's, or a per-action limit's, such as the sign-in's (ADR-0011, PLATFORM-011). A budget is a bucket that counts bytes (PLATFORM-089). In object storage, a bucket is instead a container of objects in a service that speaks S3's API, such as the backups' bucket (OPS-15). |
| Audit entry | A record of who did what, in the user's log or the workspace's log. It is never edited, except that erasing an account anonymizes its personal data (ADR-0006, ADR-0031). |
| File | Stored bytes plus metadata. A user file or a workspace file, each private or public. <!-- part: files --> |
| Avatar | The image that shows a user to others, at most one for each user, which `accounts` sets and `files` keeps. Not a file: it has no name, and is always public (ADR-0120). <!-- part: files --> |
| Picture | The image that shows a workspace, at most one for each workspace, which `workspaces` sets and `files` keeps. Not a file, as an avatar isn't (ADR-0149). A provider's picture is the image that an OAuth provider gives for its user, which becomes a new account's avatar (ADR-0145). <!-- part: files --> |
| Export | A copy of a user's data that they requested: an archive they download until it expires, which their export's job builds from every module's personal data contract (ADR-0031, ADR-0126). Where telemetry is the subject, as in the observability documents, `platform::telemetry` and its metrics, an export is instead telemetry's export of traces, logs and metrics to a collector, which every other document calls the telemetry export. |
| Personal data contract | A module's export and erasure of the personal data it stores (ADR-0031). |
| Terms of service | The terms on which a deployment offers its product, which it names by a version and by the address where a user reads them. The API keeps each user's acceptances of them, each the version and the time, and never their text (ADR-0267). The capabilities name them `terms_of_service`; the API's paths, its other fields, its events and its table call them `terms`, as in `/v1/users/me/terms` and `terms_version`. |
| Issue | An entry of the repository's issue tracker on GitHub, the home of the kinds of fact that DOC-07 gives it. |
| Release | A version that `just release` asked for, which a run of CI on `main` then signed and tagged `v<version>` (OPS-12). A final release is `X.Y.Z`. A prerelease, `X.Y.Z-rc.N`, comes before the final release of the same number, and is a version to try: a final release fixes the HTTP contract and the error codes (API-18, ERR-02), and a prerelease doesn't, while a migration that any release holds, a prerelease's included, is never edited (DATA-09). |
| Digest | The hash of an image's content, which names exactly that image. A tag can move to another image; a digest can't. |
| Image index | The list in a registry that names one image's version for each platform, with each one's SBOM and provenance. A multi-platform image's digest is its index's. |
| Capability | A feature that a deployment can turn off, or a part of the template that changes what a client offers, which the fork keeps: the capabilities endpoint lists each, a feature with whether it is on (ADR-0009, ADR-0118). |
| Scope | What an audit entry, an event or a job belongs to: a user or a workspace, or, for the jobs that PLATFORM-013 names, no one. Where telemetry is the subject, as in the observability documents and the collector's configuration, a scope is instead what a span, a log record or a metric names of the library that wrote it, in the OpenTelemetry Protocol (OTLP): its name, its version and attributes of its own. An OAuth provider's scopes are instead the access that a sign-in's authorization request asks of it. |
| Trace ID | The identifier, returned with every response that the router answers, except the health probes, that leads to a request's logs, and to its trace whenever the request ended in an error, but for a failure that came after the collector's wait (ADR-0010, OBS-08). |
| Personal data | In these documents: information that identifies a person directly, such as email addresses, names, IP addresses, user agents and text a user writes. User and workspace IDs are pseudonymous. The General Data Protection Regulation (GDPR) still counts them as personal data, so export and erasure cover them (ADR-0031), but they may appear in telemetry and audit entries. |
| Point-in-time recovery | A restore of a database as it stood at any moment its backups reach, from a base backup and the write-ahead log archived after it: what the reference deployment's bundled Postgres provides, and what it requires of a managed one (OPS-15). |

An avatar and a file's name are personal data in the glossary's sense too. <!-- part: files -->
The documents call a part an optional part while a fork can still leave it out ([ARCH-07](standards/architecture.md#arch-07-optional-parts-are-removable)). <!-- part: removal -->

The documents assume a developer knows these acronyms, and don't spell them out (DOC-06): API, ASCII, CI, CPU, DNS, HTML, HTTP, HTTPS, ID, IP, JSON, REST, RFC, SDK, SQL, TCP, TLS, UI, URL, UTC, UTF and UUID.
The documents assume a developer knows these acronyms too: CSV, GIF, JPEG, PDF and PNG. <!-- part: files -->
These names are written in capitals, and aren't acronyms to spell out: AES, BSD, CDLA, GCM, IETF, ISC, MIT, QEMU, README, S3, SHA, SIGINT, SIGKILL, SIGTERM, SOC, W3C, ZIP and ZIP64.
