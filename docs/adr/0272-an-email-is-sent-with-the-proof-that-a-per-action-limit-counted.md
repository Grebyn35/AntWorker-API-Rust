# ADR-0272: An email is sent with the proof that a per-action limit counted

## Context

SEC-13 asks a per-action limit of every action of a route that sends an email (ADR-0011): an action that sends one costs the deployment a send, and its mail server's reputation, and, where a caller names the address, as a registration, a reset or a change of the address does, floods a mailbox that the caller doesn't own. Each action's spec states its limit, and a test proves each, such as AUTH-029's; nothing checked that an action that sends an email has one, and review #68 found one that had none, which its spec then gave.

An action sends an email in two ways. Its unit of work enqueues it through `Mail::send`, as each notice of a change of an account, and an account's deletion, do; or it enqueues a job whose run sends one, as a registration that sends a code and asking for a verification code, a reset code or a change code do, whose job makes the code and sends it through `Mail::send_now` (ADR-0128), and as an export's request does, whose job sends the email that the archive is ready. A subcommand that an operator runs sends emails too, through `Mail::send`, which no route's action sends and no per-action limit counts (ADR-0271).

The alternatives were:

- **Review alone**, as before: the next route that sends an email, mostly a fork's, has its limit only if a reviewer asks for it.
- **A registry of the routes that send an email**, which a test reads, sending each route and asserting that a bucket counted it, as TEST-08 reads each route's permission. A route that sends an email and that the registry doesn't list escapes it, which is the case it guards against.
- **A proof that a job's payload carries**, from the request that counted to the job's run. A payload is JSON that serde reads, and any type that serde reads, a request's body among them, could make the proof without a count.
- **A flag of the job's kind**, an associated constant that `enqueue` asserts is false and an email's enqueue true. A scratch crate showed that `cargo check` and clippy pass such an assertion, which the compiler evaluates only as it builds the code, so only a build fails.

## Decision

Sending an email takes `platform::rate_limit::Checked`, the proof that a per-action limit counted the action and let it through, which `RateLimits::check` returns:
- `Mail::send` and `Mail::send_now` take it.
- A job whose run sends an email implements `Job<Checked>`. `UnitOfWork::enqueue_email` enqueues it, given the proof, and `Jobs::queued_email` registers it, whose handler the dispatcher gives a proof for each run. `enqueue` and `queued` take only a `Job`, so a type check refuses either for a job that implements `Job<Checked>` alone. The proof goes into no row.
- An account's deletion carries its proof in its `Erasure`, which `Erasure::own` builds with the proof that the deletion counted, and `Erasure::operator` for the operator's.
- `Checked::operator` gives the proof for an email that a subcommand that an operator runs sends, and clippy bans it elsewhere, as it bans `JobScope::attempt`.
- `Checked::for_tests` gives one to the tests, which `platform` compiles only for them.

The code doesn't compile where an action sends an email without having counted, unless it calls `Checked::operator`, which clippy refuses outside a subcommand, or gives a job that sends an email both `Job` and `Job<Checked>`, which review reads. Which bucket counts, and its limit and window, stay the action's spec's, which its test proves.

## Consequences

- SEC-13's Check names `compiler`, `clippy` and `review` for the actions that send an email, beside the test of each limit.
- A fork's route that sends an email, or that enqueues a job that sends one, without a per-action limit doesn't compile, unless it takes one of the two ways that the Decision names, which clippy and review find.
- A function between the count and the send takes the proof as a parameter, as the second factors' checks do, whose check of a recovery code tells the address with the proof of the password's check, of the completion's bucket, or of the reset's.
- A registration with email off counts in no bucket, as AUTH-029 says, and holds no proof, so it enqueues no code, which it never did with email off.
- A test that sends an email, or enqueues a job that sends one, without a request takes `Checked::for_tests`.

## Status

Proposed.
