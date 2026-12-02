# ADR-0273: An email job runs with a proof only when its row records one

## Context

ADR-0272 makes sending an email, and enqueuing a job whose run sends one, take `rate_limit::Checked`, the proof that the email may be sent. This decision changes two points of it, and supersedes none: in the item of its Decision on `Job<Checked>`, that the dispatcher gives the handler that `Jobs::queued_email` registered a proof for each run, and the item by which a unit of work refuses, in `enqueue`, a job of a kind that `queued_email` registered.

The dispatcher finds a job's handler by its kind alone, and ADR-0272's dispatcher gave the handler that `queued_email` registered a `Checked` for each run. A second payload type that declares the kind of a `Job<Checked>` as a `Job`, as `impl<P> Job<P>` does, compiles, and `enqueue` takes it without a proof. ADR-0272's refusal read the kinds that a registry registered, in a set that the registry shared with the `Database` that it was built on, so it bound the units of work of that database and its clones, which `serve` and the seed build their registries on, and no other. A process that builds no registry, such as an operator's subcommand, and a second `Database` of a process that builds one, enqueued the kind through `enqueue`, and a dispatcher then ran the job's handler with a proof that no enqueue took.

The alternatives were:

- **The refusal beside a flag.** The refusal answers in the request that enqueues, as an internal error, where a flag's dead letter shows only once the job runs. It binds one database's units of work, so the flag would still be what binds the rest, and two mechanisms of one guarantee leave a reader to work out which binds what.
- **The refusal in every `Database`**, from a list of every kind whose run sends an email, built before any database opens: a kind that a fork adds and the list misses escapes it, as a route that a registry of routes misses escapes that registry (ADR-0272).
- **A flag whose default is false**, for an insert that names no value. A deploy runs the previous release's replicas beside the new release's, against one table (ADR-0045, DATA-10), and the previous release inserts the jobs of its emails without the column: the new release's dispatcher would move each that it claims to the dead-letter state, and a registration's code or a reset's would be lost while the deploy runs. A later release could drop the default once no release before the column runs, so that every insert names a value. The API's code holds one insert, which names it, so dropping it would bind only an insert written by hand, which would then write the value that its author chooses.
- **A nullable column**, null for the previous release's rows: null would mean what true means, as a third state that each reader handles.

## Decision

The table `jobs` holds `may_send`, a boolean that isn't null, whose default is true. Its name isn't `checked`, which names the proof (CODE-11). `UnitOfWork::enqueue_email`, which takes a `Checked`, writes true, and `UnitOfWork::enqueue`, which takes none, false, through the one insert into `jobs` that the API's code holds.

The handler that `Jobs::queued_email` registers gets a `Checked` for a run only of a job whose `may_send` is true. The run of a job of such a kind whose `may_send` is false fails with a failure that every attempt would meet, before its payload is read, so the handler doesn't run, and the job moves to the dead-letter state at once, whose `ERROR` line names the kind and the failure, as every dead letter's does (PLATFORM-114, PLATFORM-014). The run of a job of a kind that `Jobs::queued` registered reads no `may_send`.

`enqueue`'s refusal of a registered kind goes, with the set of kinds that each `Database` held, and its behavior's ID is retired: the flag binds every unit of work of a release that holds the column, of any database and in any process, where the refusal bound one database's.

An insert that names no `may_send` writes true. The previous release's replicas insert so while a deploy runs both, and the jobs of their emails send as they did; the rows that wait as the column is added hold true too.

The rest of ADR-0272 stands: `Checked`, `Mail::send` and `Mail::send_now` taking it, `Job<Checked>`, `enqueue_email`, `queued_email`, whose handler gets a proof for each run of a job whose `may_send` is true, `Checked::operator` and `Erasure::checked`.

## Consequences

- SEC-13's Check names PLATFORM-114's test where it named the refusal's.
- A second payload type of an email job's kind, enqueued through `enqueue`, in whatever process a unit of work enqueued it, sends nothing from a dispatcher that reads `may_send`. The request that enqueued it succeeds, and the defect shows as a dead letter, whose line, count in `platform.job_runs` and alert, `JobsDeadLettered`, name the kind, in place of the request's internal error.
- A replica of a release before the column reads no `may_send`. While a deploy runs it beside a release that holds the column, it runs with a proof such a job that the new release enqueued, if it claims it.
- An insert by hand that names no `may_send`, such as a test's that stands for an enqueue, runs its job as one that `enqueue_email` wrote.
- Once the previous release holds the column, a kind whose payload type comes to implement `Job<Checked>` in place of `Job`, or `Job` in place of `Job<Checked>`, is a new kind: the jobs of it that one release enqueues through `enqueue` hold `may_send` false, and the other release's registration of the kind through `queued_email` moves them to the dead-letter state. The release that adds the column runs as `Job<Checked>` three kinds that the previous release ran as `Job`, `platform.send_email`, `auth.send_verification_code` and `accounts.export`, whose jobs that the previous release enqueued take true.
- A migration adds the column without rewriting the table, since Postgres keeps the default for the rows that exist, as a run of the pinned image showed, and its `NOT NULL` as a constraint that is `NOT VALID`, which the next migration validates (DATA-10).

## Status

Proposed.
