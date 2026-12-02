# ADR-0272: A route's email is sent with the proof that a per-action limit counted

## Context

SEC-13 asks a per-action limit of every action of a route that sends an email (ADR-0011): an action that sends one costs the deployment a send, and its mail server's reputation, and, where a caller names the address, as a registration, a reset or a change of the address does, floods a mailbox that the caller doesn't own. Each action's spec states its limit, and a test proves each, such as AUTH-029's; nothing checked that an action that sends an email has one, and review #68 found one that had none, which its spec then gave.

An action sends an email in two ways. Its unit of work enqueues it through `Mail::send`, as each notice of a change of an account, and an account's deletion, do; or it enqueues a job whose run sends one, as a registration that sends a code and asking for a verification code, a reset code or a change code do, whose job makes the code and sends it through `Mail::send_now` (ADR-0128), and as an export's request does, whose job sends the email that the archive is ready. A subcommand that an operator runs sends emails too, through `Mail::send`, whose emails no route's action sends and no per-action limit counts (ADR-0271).

The alternatives were:

- **Review alone**, as before: the next route that sends an email, mostly a fork's, has its limit only if a reviewer asks for it.
- **A registry of the routes that send an email**, which a test reads, sending each route and asserting that a bucket counted it, as TEST-08 reads each route's permission. A route that sends an email and that the registry doesn't list escapes it, which is the case it guards against.
- **A proof that a job's payload carries**, from the request that counted to the job's run. A payload is JSON that serde reads, and any type that serde reads, a request's body among them, could make the proof without a count.
- **A flag of the job's kind**, an associated constant that `enqueue` asserts is false and an email's enqueue true. A scratch crate showed that `cargo check` and clippy pass such an assertion, which the compiler evaluates only as it builds the code, so only a build fails.
- **A check of the source that a kind is declared once**, which `check-layout` would read, against a second implementation of a kind. A reading of the text meets the forms that write a kind, or implement `Job`, other than as it reads them: an escape that spells a kind otherwise, `Job` imported under another name, a header that rustfmt splits over lines, `impl<P> Job<P>`, a macro.
- **A flag on the job's row**, which `enqueue_email` would set and the dispatcher would read before it gives a run a proof. It would bind every process that enqueues, a subcommand's and a unit of work of another database among them, at the cost of a migration of `jobs`, where the refusal binds the units of work of the database that a registry is built on, which holds for every route's action: a second implementation of a kind is written on purpose, and only a route's action has the limits of SEC-13.

## Decision

Sending an email takes `platform::rate_limit::Checked`, the proof that it may be sent, which a route's action gets from `RateLimits::check` once a per-action limit counted it and let it through. The pipeline's user limit counts through a function of `platform`'s own, which gives none.
- `Mail::send` and `Mail::send_now` take it.
- A job whose run sends an email implements `Job<Checked>`, `platform.send_email` among them. `UnitOfWork::enqueue_email` enqueues it, given the proof, and `Jobs::queued_email` registers it, whose handler the dispatcher gives a proof for each run, standing for the one that `enqueue_email` took, through which alone a unit of work of the registry's database enqueues the kind, as the next item says. `enqueue` and `queued` take only a `Job`, so a type check refuses either for a job that implements `Job<Checked>` alone. The proof goes into no row.
- The dispatcher finds a job's handler by its kind alone, so a second implementation of `Job` that declares the kind of a `Job<Checked>`, of the same payload type or of another, as `impl<P> Job<P>` does, would be enqueued without a proof and run that job's handler with one. A unit of work of the database that the registry is built on refuses, in `enqueue`, a job of a kind that `queued_email` registered, at run time, as an internal error, and enqueues nothing (PLATFORM-113): the refusal reads the kind as the program holds it, whatever implementation, macro or spelling wrote it. `serve` and the seed build their registry on the database that their routes use, so it binds every route's action.
- `Erasure::own` takes the proof that the user's deletion counted, and `Erasure::checked` gives the deletion's email one, standing for it, or, for `Erasure::operator`'s, for the operator's.
- `Checked::operator` gives the proof for an email that a subcommand that an operator runs sends, which no per-action limit counts, since no route's action sends it. Clippy keeps it to such a subcommand, as it keeps `JobScope::attempt`, and keeps `Erasure::operator` to the operator's deletion.
- `Checked::for_tests` gives one to the tests, which `platform` compiles only for them.

The code doesn't compile where a route's action sends an email, or enqueues a job that sends one, without having counted in a per-action limit, unless it calls `Checked::operator` or `Erasure::operator`, which clippy refuses outside the operator's subcommands, or gives a job's kind a second implementation of `Job`, whose enqueue fails at run time. Which bucket counts, and its limit and window, stay the action's spec's, which its test proves.

## Consequences

- SEC-13's Check names `compiler` and `clippy` for the actions that send an email, and PLATFORM-113's test for the refusal, beside the test of each limit.
- A fork's route that sends an email, or that enqueues a job that sends one, without a per-action limit doesn't compile, or, through a second implementation of a job's kind, fails as it enqueues, unless it calls one of the operator's two, which clippy refuses.
- A function between the count and the send takes the proof as a parameter, as the second factors' checks do, whose check of a recovery code tells the address with the proof of the user's bucket of password checks, of the completion's bucket, or of the reset's.
- A registration with email off counts in no bucket, as AUTH-029 says, and holds no proof, so it enqueues no code, which it never did with email off.
- A test that sends an email, or enqueues a job that sends one, that no per-action limit counted takes `Checked::for_tests`.

## Status

Proposed.
