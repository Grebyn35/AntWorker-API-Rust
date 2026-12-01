# AntWorker API

A Rust API for workspace-based products, built as a template: a product starts from a repository made from it, and adds its own modules. [docs/spec/](docs/spec/README.md) states what each module guarantees.

## What the template holds

Each module has a spec, and [docs/architecture.md](docs/architecture.md) says how they fit together:

- [accounts](docs/spec/accounts.md): the user record, a user's export and deletion of their data, and their acceptances of the deployment's terms of service, and the operator's deletion of the account that holds an address.
- [auth](docs/spec/auth.md): registration, signing in, and sessions.
- [workspaces](docs/spec/workspaces.md) and [access](docs/spec/access.md): workspaces, their members, and the roles and permissions that decide what a member may do.
- [audit](docs/spec/audit.md): who did what, in a log of each workspace and of each user.
- [realtime](docs/spec/realtime.md): one stream of events for each signed-in client.
- [system](docs/spec/system.md): what the running deployment offers its clients, and demo data for development.
- [platform](docs/spec/platform.md): the mechanisms every module uses, such as the unit of work, background jobs, sending email, events and telemetry.
- [invitations](docs/spec/invitations.md): inviting someone to a workspace by email. <!-- part: invitations -->
- [files](docs/spec/files.md): the files that users upload, a workspace's and a user's own. <!-- part: files -->
- [superadmins](docs/spec/superadmins.md): a deployment's superadmins, who list every workspace, and create, transfer and delete workspaces. <!-- part: superadmins -->
- [client_telemetry](docs/spec/client_telemetry.md): the telemetry that a consenting user's clients send to the deployment. <!-- part: client_telemetry -->

Around the API, the repository holds a reference deployment on one server, with its backups, an observability stack, and the pipeline that builds, checks and releases the images: [Documentation](#documentation) lists where each is described.

## Starting a product

A product starts from a repository that GitHub's "Use this template" makes from the template, takes a name of its own, and adds its modules: [docs/guides/starting-a-product.md](docs/guides/starting-a-product.md) and [docs/guides/adding-a-module.md](docs/guides/adding-a-module.md) walk through each. Who may start one follows from the template's license ([License and suggestions](#license-and-suggestions)).

## Quickstart

Requires Rust (through rustup), Docker, and these tools, at the versions that the `justfile` pins: [just](https://github.com/casey/just), [cargo-deny](https://github.com/EmbarkStudios/cargo-deny), sqlx-cli for `just prepare` and `just checks`, whose install command `just/generate.just` gives, and [watchexec](https://github.com/watchexec/watchexec) for `just dev`. `just setup` installs the Rust toolchain that `rust-toolchain.toml` pins, and checks the tools' versions.

```
just              # lists the tasks, by group, each with what it does; those only CI runs are left out
just setup        # checks the tools, and writes .env from .env.example, with generated passwords
just dev          # starts Postgres, migrates, and runs the API, restarting it when the code changes
just dev observe  # the same, with the observability stack (docs/operations/observability.md)
just seed         # fills the development database with demo accounts and workspaces, and prints how to sign in
just ci           # runs the checks CI runs before it publishes, but setup-smoke, the image's on this platform
just release      # shows the versions that can come next; `just release 1.0.0` releases main as 1.0.0 (docs/operations/release.md)
```

While `just dev` runs, http://127.0.0.1:8080/docs shows the API reference of the running code, from which a browser can call the API, signed in as an account that `just seed` created, and http://127.0.0.1:8025 shows every email the API sent. `just seed` fills a database once. To fill it again, recreate the database with the commands that [the guide to adding a module](docs/guides/adding-a-module.md#migrations-and-the-query-cache) gives for editing a migration.

## Documentation

- [docs/architecture.md](docs/architecture.md): how the API is built.
- [docs/standards/](docs/standards/README.md): the rules every change follows.
- [docs/spec/](docs/spec/README.md): what each module guarantees.
- [docs/adr/](docs/adr/): the architecture decision records (ADRs), each decision with why it was made.
- [docs/coverage.md](docs/coverage.md): every foundational area of the API, and where it is decided.
- [docs/guides/starting-a-product.md](docs/guides/starting-a-product.md): starting a product from the template, under a name of its own.
  It says how the product chooses the parts of the template that it keeps, too. <!-- part: removal -->
- [docs/guides/adding-a-module.md](docs/guides/adding-a-module.md): adding a module with `just new-module`, and adding a route to one.
- [docs/operations/deploy.md](docs/operations/deploy.md) and [docs/operations/backups.md](docs/operations/backups.md): the reference deployment on one server, how to set it up, deploy a release and roll one back, and the database's backups and restores.
- [docs/operations/observability.md](docs/operations/observability.md): the logs, traces, metrics, dashboards and alerts, and how to follow a request from its trace ID, with the [metric catalog](docs/operations/metrics.md).
- [docs/operations/runbooks.md](docs/operations/runbooks.md): what to do when an alert fires.
- [docs/operations/ci.md](docs/operations/ci.md) and [docs/operations/release.md](docs/operations/release.md): the pipeline, the image, and releases.
- [docs/operations/threat-model.md](docs/operations/threat-model.md) and [docs/operations/asvs.md](docs/operations/asvs.md): what the API and its reference deployment protect, and from whom, and how they stand against each requirement of the security bar.
- [SECURITY.md](SECURITY.md): how to report a vulnerability.
- [CHANGELOG.md](CHANGELOG.md): what each release changes, and what a fork ports from it.
- [CLAUDE.md](CLAUDE.md): the working rules for Claude Code sessions.
- [.claude/](.claude/): the Claude Code agent and skill definitions, with the conformance reviewer.

## License and suggestions

The template has no license, as ADR-0265 records: anyone may read it, and nobody but its owner may build on it. An issue or a pull request that suggests a change is read as time allows, and none is promised an answer or a merge.
