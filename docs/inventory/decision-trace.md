# Decision trace

Where each commitment in the recommendation text of D1 to D36 ([SYNTHESIS.md](SYNTHESIS.md)) is carried: by a rule in `docs/standards/`, a behavior or design section in `docs/spec/`, or `docs/architecture.md`. It checks a fixed list, so it converges: each commitment is carried, contradicted or not yet carried.

It lists the commitments that the rules refine or contradict, and those not yet carried, each with the step that carries it. Every other commitment is carried as its recommendation text states it.

## Use

- **Writing an ADR:** write it from the rules as they stand. The table below lists where the recommendation text and the rules differ, and the rules are the decision.
- **Writing the spec of a module or a foundation part:** carry every commitment listed for it under "Not yet carried".

## Recommendation text that the rules refine

The rules narrowed or completed these on purpose. The ADR states the rule's version.

| Decision | Recommendation text | The rule that refines it |
|---|---|---|
| D6 | Audit every successful state change | DATA-22: platform bookkeeping and scheduled maintenance, such as the invitation expiry sweep, aren't audited |
| D7 | Public files never expose their original file name, on any route | SEC-11 (D115): a public file's name reaches only those who may read the file; its public download, which anyone may make, names it by its ID and its kind's extension alone (D116) <!-- part: files --> |
| D8 | Constraint violations map to 4xx | ERR-05: each constraint a repository relies on maps to a domain outcome; an unexpected violation is `Internal` |
| D8, D10, D11 | Every response is a problem with a trace ID; the SDK samples every trace; an IP limit applies to every route | API-07, API-16, OBS-08, OBS-15, SEC-13 and OPS-05 exempt the health probes |
| D10 | Every log line carries the trace and span IDs | OBS-02: a line written inside a span carries them |
| D31 | The contract has, optionally, a precondition for erasure, such as "transfer or delete shared workspaces first" | The `accounts` spec's "Deleting an account": `PersonalData` has `columns` and `erase`, and the one precondition, D16's, is asked of `access`, which `accounts` uses, before any contract erases (ACCOUNTS-012, ACCESS-008) |
| D31 | Export excludes other members' data and whole-workspace content | The `accounts` spec's "What an export holds": the content of every workspace whose only member is the user is exported, the same workspaces that a deletion deletes (D40) |
| D31 | The job collects every module's part into one archive and stores it in object storage, where it expires after a short time | D126 and the `accounts` spec's "Exporting": the job stores each module's documents, deflated, in Postgres, and with `files` holds the files' objects in the bucket; the download lays out one ZIP file from them, by ranges. D127: an export lasts 7 days from the moment it is ready |
| D29 | `just rename <name>` rewrites the product name everywhere: crates, the binary, the image, service names, telemetry service names and email branding | ARCH-15: the crates' names don't carry the product's name, and the image takes the name of the repository that publishes it; the files hold the name, as the emails show it, and its slug, which names the binary and the service, and `just rename` replaces both forms |
| D29 | OAuth providers and the client telemetry module are removable; the core modules are not, and the client telemetry module is registered only in the composition root | ARCH-07 also makes removable each part that gives a product its workspace shape, the `invitations` module among them (D39), and the `files` module, with the avatars and workspace pictures (D117); the client telemetry module is registered where every module part is, in the files that every module shares, on lines that carry its marker |
| D22 | A Cargo workspace with two crates | ARCH-01: the API has two crates, and a third, `xtask`, holds the custom CI checks |
| D22 | The service holds the transaction boundary | The platform spec's unit of work: the route opens it and the service commits it |
| D22 | Traits exist only where there are two real implementations | ARCH-13 also allows traits that invert a dependency |
| D25 | Each type's constructor trims | AUTH-003: a password isn't trimmed |
| D15 | `vX.Y.Z` tags publish releases, and `vX.Y.Z-rc.N` tags prerelease images | OPS-12: `just release` sets the app's version, and the run on `main` that passes with it releases it and creates its tag `vX.Y.Z` or `vX.Y.Z-rc.N` |
| D15 | A single-host rolling deploy | OPS-14 and architecture.md §9: a deploy starts every new replica, as a second color, before it stops the old ones (D45) |
| D20 | Startup logs the computed connection budget | OPS-18: each instance logs the connections it opens, since it can't know how many replicas run, and a deploy refuses replicas whose budget doesn't fit |
| D11 | Caddy sets security headers | SEC-12: the API sets its security headers on every response, and the proxy sets HSTS |
| D21 | Workflows are split by purpose: pull requests and `main`, release tags, and scheduled jobs | OPS-10: `ci.yml` for pull requests and `main`, whose runs on `main` also publish and release, and `scheduled.yml` for scheduled jobs |
| D21 | A release tag attaches build provenance | OPS-12: the build attaches the SBOM and the provenance to every image, and a release signs the index that holds them |
| D21 | The required checks are applied as branch protection by a script | OPS-10: `docs/operations/ci.md` lists the required checks, says how to require them, and leaves requiring them to the repository owner |
| D20 | Runtime threads come from configuration | PLATFORM-109: the async runtime sizes itself to the CPUs the container may use, so no two deployments would set it differently, and it isn't a setting |
| D27 | Nothing outside `docs/inventory/` refers to the old API | DOC-13 extends the exception to `docs/MIGRATION.md`, to CLAUDE.md's pointer to the inventory, to `docs/standards/docs.md`, which names it, and to the `conformance-review` skill, which reads this file |
| D27 | ADRs hold the context of a decision, and a later ADR supersedes an earlier one rather than editing it | DOC-10 (ADR-0263): an ADR is corrected as any document while it is proposed, and once accepted only its status changes, from `Accepted.` to superseded |
| D6 | IP addresses and user agents are visible only with the dedicated permission from D2 | SEC-18 (D166): in a workspace's log, only to a reader whose role holds `audit.read_clients`; a user sees those of the entries that were theirs, in their own read and their export (AUDIT-010, ACCOUNTS-024) |
| D6 | Retention is a bounded setting | AUDIT-011 (D168): `AUDIT_RETENTION_DAYS`, from 90 to 3,650 days, and the database keeps `app` from deleting an entry recorded in the last 90 days other than through the foreign keys of a user's or a workspace's deletion (AUDIT-005) |
| D32 | A keyed hash only for verification codes and rate-limit keys | SEC-18 adds emails in audit entries, which D32's own principle covers: they are guessable |
| D36 | A security failure recorded during sign-in answers with that failure | ARCH-11 covers every recorded security failure, such as refresh-token reuse (AUTH-012) |
| D18 | The cookie transport, CSRF protection, a CORS allowlist for web origins, and signed URLs for private downloads are built later, as additions | D61: each is built with the part it belongs to: the cookie, CSRF protection and the allowlist with `auth`, a stream through the cookie with `realtime`, and signed URLs with `files` |
| D26 | OWASP ASVS Level 2 is the security bar | The security rules' introduction: Level 2 of version 5.0.0, but for requirement 6.3.3, since every user may add a second factor and every superadmin must (D63), and for the requirements that the threat model's Relaxed requirements lists, each with its reason and the controls that stand in for it (D198, D207) |
| D13 | The outbox dispatcher is one of the periodic jobs, each of which runs once per interval across the fleet | The platform spec's Jobs: every replica runs a dispatcher that claims each queued job under a lease of its own, so queued jobs spread over the replicas, and only periodic jobs run once per interval across the fleet |
| D35 | The server closes or re-filters the affected streams | PLATFORM-031: the hub closes them, and the client's reconnect reads the memberships as they then stand, so every change of access takes the path of a reconnect and its replay |
| D11 | Each user holds a capped number of concurrent streams | REALTIME-006: at most 10 on each replica, which that replica's hub counts |
| D30 | Bucket versioning for object storage is recommended and documented | OPS-22 (D202): each bucket of the deployment has its versioning on, and a lifecycle rule that expires each noncurrent version `BUCKETS_KEEP_DELETED_DAYS` days after it became one, 7 unless the setting says otherwise, where its key pair on the server may neither delete a version nor change either, which `just server-check` tries; with the setting at 0, for a provider that can't keep a version from a key pair, a bucket keeps no version for more than a day, as D102 had every bucket |

## Contradictions in the first slice

None.

## Not yet carried

### In the first slice

None.

### For later steps

Modules carry their own; the build order step of each other area is in parentheses, as in [MIGRATION.md](../MIGRATION.md#foundation).

| Module or area | Commitments |
|---|---|
| Template (6) | a GitHub template repository (D29) |
