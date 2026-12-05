# Code rules (`CODE`)

## Toolchain and formatting

### CODE-01 One toolchain, edition 2024
Every crate uses edition 2024. The toolchain version is pinned in `rust-toolchain.toml`, and CI, the image build and local builds all use it.
- Why: every machine builds the same code the same way (ADR-0021).
- Check: `compiler`, plus `ci: check-pins` (the forms that its rows in `docs/operations/ci.md` name), plus `review` (a toolchain that CI, the image build or a local build takes in a form that `check-pins` doesn't refuse).

### CODE-02 Formatted by `rustfmt`
Code uses `rustfmt` with the repository's `rustfmt.toml`.
- Why: formatting is never a review topic.
- Check: `ci: fmt-check`.

## Lints

### CODE-03 Clippy warnings are errors
CI runs clippy with `-D warnings` and the lint set in `[workspace.lints]`. That set denies:
- `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `dbg_macro`
- `print_stdout`, `print_stderr`
- `cast_possible_truncation`, `cast_possible_wrap`, `cast_sign_loss`
- `let_underscore_must_use`, `let_underscore_future`, `unused_result_ok`
- `allow_attributes`, `allow_attributes_without_reason`, so every exception to a lint is an `#[expect]` that states its reason, and fails once nothing triggers the lint

`clippy.toml` allows `unwrap` and `expect` in tests only. Printing is allowed in five places. Two print through an `#[expect]` that states its reason: the API binary's `main.rs`, for its startup line before logging exists (OPS-03) and for the accounts that `seed` reports once it finishes (SYSTEM-003), and the checks and the other tasks in `xtask`, for their output. Three print where clippy's print lints don't reach: a build script, for the instructions it prints to Cargo, which the lints don't cover; the watch of the tests' telemetry in `platform::telemetry::testing`, which writes the lines of a test that runs on to stderr through `std::io`, which the lints don't see (TEST-06); and the end-to-end tests' report of where their servers keep their stores, which writes its line to stderr through `std::io` once a run's first server starts ([CI](../operations/ci.md#checks-that-exist)).
`main.rs` also prints what a subcommand that an operator runs shows them, such as what `delete-account` would delete (OPS-03, ACCOUNTS-040).
It prints the deployment's superadmins that way too (SUPERADMINS-008). <!-- part: superadmins -->
- Why: no panics in production code, no lossy numeric casts, no silently dropped results (ADR-0017).
- Check: `clippy`, `ci: check-instrument` (an `#[expect]` of a print lint only in the binary's `main.rs` and in `xtask`), plus `review` (what `main.rs` prints).

### CODE-04 No `unsafe`
`unsafe_code` is set to `forbid` for the whole workspace.
- Why: nothing in a web API needs it, and forbidding it removes a whole class of bugs.
- Check: `compiler`.

### CODE-05 No blocking calls in async code
Code the API runs never blocks its async runtime:
- Blocking file I/O is banned through `disallowed-methods` in `clippy.toml`.
- CPU-heavy work, such as password hashing, runs on a blocking thread, through the `platform` helper that moves it there, adds its span (OBS-06) and gives it its turn (OPS-07). No other code moves work to a blocking thread itself; file I/O goes through `tokio::fs`, which runs each call on tokio's own blocking threads.
- A dependency that blocks inside an async call is allowed only where the spec of the area that uses it names the call and when it runs.

Tests and the test support may block, because each test runs on an async runtime of its own.
- Why: one blocked worker thread stalls every request scheduled on it.
- Check: `clippy` (`disallowed_methods`), plus `review` for CPU-heavy work and for dependencies.

### CODE-06 Time and randomness come from `platform`
Code in this workspace outside `platform::clock` doesn't read a clock (`Utc::now`, `SystemTime::now`, `Instant::now`, or the `elapsed` of a time it holds) or wait on one: `std::thread::sleep`, `tokio::time::sleep`, and the timed waits of threads, condition variables and channels, but for two reads of `SystemTime::now`, each under an `#[expect]` that states its reason: by `just new-module`, which names the migration it writes after the moment it writes it (ARCH-03), and by each task that creates a database of its own, which names it after the second it was created, so that a later run knows one that a stopped run left (OPS-21). Every wait for a time to pass that the Rust of this workspace makes goes through the clock's `sleep`, but for the waits on the real time that the next paragraph names. Only the binary's `main.rs` hands the system clock, through `platform::clock`, to what it builds: every other piece of code, the tests included, waits on the clock it's given, but for those waits. Timeouts inside dependencies, such as the request timeout layer or an HTTP client timeout, are configured durations, not waits this rule covers. Nor does it cover a dependency's own read of the system's clock where a protocol asks for the time of day, which the API's clock doesn't give, as for the `Date` of an email and of a response, the time at which a certificate is checked, and a log line's timestamp.
The time that signs a request to the bucket is one too ([platform spec](../spec/platform.md#storage)). <!-- part: files -->

The waits on the real time are the watch of the tests' telemetry, which waits on a thread of its own for a test that may hold its runtime's thread forever (TEST-06), and those of two end-to-end tests whose client reads a stream on a thread of the test. The test of a deploy with an open stream waits at most a minute for each frame that it awaits from its client, so that an event that the deploy loses fails the test (REALTIME-004, TEST-06). The test of the proxy's own line of a response that a replica ends short waits at most a minute for the stream's opening, then at most a minute for its client to end (OBS-04, TEST-06).
A test of what the files bucket keeps of an object waits on the real time too, for the bucket's clock to pass into another second, which the `Date` of the bucket's answers shows (TEST-06). <!-- part: files -->

A shell's loop that an end-to-end test runs in a container, and a script that k6 runs for the load tests, run where no clock of the workspace does: what they read of the time, and their waits between polls, use what runs there, such as a shell's `date` and `sleep`, or JavaScript's `Date.now` and k6's `sleep` (TEST-06, OPS-16).
Code outside `platform` doesn't create its own random number generators.
- Why: tests control time, and every secret comes from the operating system's secure random source (ADR-0023, SEC-03).
- Check: `clippy` (`disallowed_methods` bans the clock reads and waits of the dependencies, and `disallowed_types` the system clock's type outside `main.rs`; a dependency that brings a clock or a random number generator brings its bans with it), plus `ci: check-instrument` (the identifier `SystemClock` in no Rust file of `crates/` but `crates/platform/src/clock.rs` and `crates/app/src/main.rs`, as the doc of [`system_clock.rs`](../../crates/xtask/src/instrument/system_clock.rs) says it reads one).

### CODE-07 Shell passes shellcheck
Every recipe of the justfile and the files it imports that runs on Linux and macOS, and every shell script under `deploy/`, passes shellcheck with no finding, a script together with the files it sources. A finding is disabled only by a directive on the line before the command it concerns, with a comment that states the reason. A script under `deploy/` writes a value with `printf '%s\n'`, never with `echo`, and no function of it, or of a file it sources, assigns a variable that its top level sets.
- Why: in shell, a quoting slip runs a different command than the one written, and a script that deploys or restores runs where a mistake costs the most (ADR-0021). A server's `sh`, such as Ubuntu's dash, reads a backslash in `echo`'s arguments as an escape, and `\c` ends its output, while the tests' server, on Alpine, writes it as it is. Every variable of `sh` is global, so a function that assigns one the top level sets changes what the rest of the script reads.
- Check: `ci: check-shell`, which reads a script's `echo` and its functions as the doc of [`scripts.rs`](../../crates/xtask/src/shell/scripts.rs) says, plus `review` (an `echo` in a form that the doc doesn't name, such as one with a quote between its letters, or a command that an expansion names).

## Size

### CODE-08 Files stay under 500 lines
A Rust file of a crate's `src/`, a shell script under `deploy/`, and the justfile and each file it imports hold at most 500 lines each, and no other file is counted, such as a Compose file. A Rust file of a crate's `src/` counts its lines before its test module, which is its last item, and one over the limit is split into a directory of modules with the same name (ARCH-03); a test file, under a crate's `tests/`, isn't counted. A shell script under `deploy/` counts all its lines, and one over the limit is split into files that it sources, by task, as `deploy.sh` sources `deploy/tasks/`. The justfile and each file it imports count all their lines: the justfile holds the settings, the variables and the tasks that run the others, and imports the rest from `just/`, where `just/<group>.just` holds the tasks of one group that `just --list` shows, with the private tasks they run.
- Why: a file a reader can hold in mind at once, whatever its language.
- Check: `ci: check-layout`, which finds a Rust file's test module as the comment of [`rust/test_module.rs`](../../crates/xtask/src/rust/test_module.rs) says, and refuses a Rust file of a crate's `src/` that `syn` can't parse, or in which an item follows the test module.

### CODE-09 Functions stay short
Clippy's `too_many_lines` threshold is 80 and its `too_many_arguments` threshold is 6. A function over either threshold is split, or its arguments are grouped into a type.
- Why: a long function hides more than one responsibility.
- Check: `clippy`.

## Naming

### CODE-10 Rust naming conventions
Names follow the Rust API Guidelines: `UpperCamelCase` for types and traits, `snake_case` for functions, modules and fields, and `SCREAMING_SNAKE_CASE` for constants. Conversions use `as_`, `to_` and `into_` as those guidelines define.
- Why: the conventions every Rust developer already reads fluently.
- Check: `compiler` (built-in naming lints), plus `review`.

### CODE-11 One name per concept
A concept has the same name in code, SQL, the API and the docs: a workspace is a workspace everywhere, a member is a member. The terms are defined in the glossary in [docs/architecture.md](../architecture.md). A term names one concept, but for one to which the glossary gives a second meaning, with the words that tell which is meant, as it gives an export and a turn. Where two events whose names give one resource tell two audiences of one change, the change takes a verb in each event's name, as API-19 says. The standard columns of DATA-02 keep their names in every table, since they describe the row; the API names a resource's field for what it means to the resource, such as a membership's `created_at`, which is when the member joined, as `joined_at`, and the module's model maps one to the other.
- Why: two names for one thing make readers think there are two things, and one name for two makes them think there is one. A standard column named for each table's meaning would break the shared trigger and the schema checks that read the names.
- Check: `review`.

## Dependencies

### CODE-12 Dependencies are declared once and kept minimal
Versions live in `[workspace.dependencies]`, and each crate inherits them. Default features are turned off unless needed. Each crate turns on the features it uses of each dependency, instead of relying on another dependency to turn them on. A crate declares only the dependencies its code names: a normal one in its `src/` or build script, a development one there or in its tests, examples and benches, and a build one in its build script.
So a dependency that only a part of the template that the fork left out used goes with it. <!-- part: removal -->
Git and path dependencies outside the workspace are not allowed.
- Why: one version of each crate, and a smaller build and attack surface.
- Check: `ci: deny` (`cargo-deny` bans), `ci: check-deps` (each dependency is named in the code its kind builds), plus `review`.

### CODE-13 Dependency licenses are permissive
`cargo-deny` allows only permissive licenses: MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, 0BSD, ISC, Zlib, Unicode-3.0. It checks every crate that a build for one of the targets `just deny` names compiles: the platforms a developer builds on, and the image's. Any other license needs a rule change, and joins `about.toml`'s list of them too (OPS-23).
- Why: the template has no license so far, and a copyleft dependency would close off options (owner question Q1).
- Check: `ci: deny`.

### CODE-14 A new dependency states its purpose
The commit that adds a dependency says, in its message, what it is for and why the standard library or an existing dependency doesn't cover it, as does a pull request that brings it.
- Why: every dependency is code you maintain but didn't write.
- Check: `review`.

## Shape

### CODE-15 No dead code, no commented-out code
Unused items are deleted, not kept behind an exception to the `dead_code` lint. So is a parameter to which every caller gives the same value, such as a literal that names what a helper looks for, with the branches that only another value reaches, but one that carries a decision of the caller's into the queries of ARCH-10, in a repository or a job's `jobs.rs`, which make none, such as the minutes that a code lasts, which `auth`'s service gives the repository's `codes::replace`, or a proof's, such as a `Checked`, whose value is one and which a function takes for what holding it proves (ADR-0272). The exception covers no other code, such as a helper module of `platform`. Of an item that code outside the tests calls, a caller that only the tests compile counts among a parameter's callers only where it gives a stand-in that TEST-04 lists, such as a test clock, or a watcher of the test's own that TEST-07 names. Code that has been commented out is deleted. An item of `platform`'s public API is used when code outside the tests calls it, or when the platform spec's Interface names it, since that section is the contract modules are built against, such as `JobContext`'s attempt, which a job's handler may read. An item that only the tests use is compiled only for them, with `#[cfg(test)]` or, for the tests of other crates, the `test-support` feature (TEST-05); any other item that only tests call is dead. A test target that includes another's support module through `#[path]`, as the end-to-end tests include the integration tests', excepts `dead_code` on that module's declaration alone, with its reason, since the target the module belongs to uses all of it, and the lint checks it there.
- Why: dead code costs reading time and implies a requirement that doesn't exist.
- Check: `clippy`, `ci: check-layout`, `ci: check-openapi`, plus `review`, each for what its item below says.
  - `clippy`: `-D warnings` refuses the `dead_code` lint, which a build only warns of, so code in progress still builds, in a run over the targets the image builds, without the tests' features, as well as one over every target; `app` exposes only its composition entry point publicly, so every module item is crate-visible and covered.
  - `ci: check-layout`: no exception to `dead_code` in the code or the tests of `platform` and `app` but on a module that `#[path]` names, and no public item of `platform` of a kind that the doc of [`crates/xtask/src/unused.rs`](../../crates/xtask/src/unused.rs) says it reads, outside what only the tests compile, that no code outside the tests names and the Interface doesn't.
  - `ci: check-openapi`: the schema of each `ToSchema` that a file of `app` writes is a component of `openapi.json`, as API-17's Check says.
  - `review` for an unused public item whose name another item shares, which the check can't tell apart, for the public items of the kinds it doesn't read, such as fields, variants and trait methods, for a parameter that takes one value, and for commented-out code.

### CODE-16 Public items are documented
Every public item in `platform`, and every item a module re-exports from `mod.rs`, has a doc comment (DOC-02).
- Why: a module's API is read far more often than it is written.
- Check: `compiler` (`#![deny(missing_docs)]` in `platform`'s `lib.rs`), plus `review` for module APIs.
