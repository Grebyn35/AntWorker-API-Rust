# ADR-0284: Loki counts each of a client's log records within a bound

## Context

The telemetry proxy's budgets count the bytes of the clients' batches (ADR-0176). Loki, which keeps their log records, counts more. The pinned Loki, 3.7.10, showed in bounded containers, with the repository's configuration:

- **What it counts.** Its limit of ingestion counts each record's line and the name and value of each entry of its structured metadata. It writes on each record the attributes of its resource that aren't labels, and its scope's name, version and attributes, which a batch holds once for all of them, and a map's name before each of its keys. It counts no entry whose value is empty, and each of two that share a name. A batch of 1,000 records of one character, whose resource named a `service.version` of 60,000 characters, counted 60,045,890 bytes.
- **What it refuses of a record alone.** It answers 400 to the push of a record more than 7 days old, more than 10 minutes ahead, more than an hour behind the newest record of its stream, with a line of more than 262,144 bytes, or with more than 65,536 bytes or 128 entries of structured metadata, and keeps the push's other records. The collector's exporter reads the 400 as the whole push's failure: it counts every record of the push in `otelcol_exporter_send_failed_log_records`, which `CollectorDroppingTelemetry` reads, though Loki kept the others (#111). The records of every client of a service share a stream, or the shards that Loki splits it into, so a user's line that their client held while it was offline for an hour is more than an hour behind another user's.
- **What it refuses of a push.** A push that counts more than Loki's burst, 6 MiB by default, is refused with 429, whatever comes after it. And a push whose message from Loki's distributor to its ingester holds more than 4 MiB is refused with 503: a batch of 262,094 records of 4 bytes each, within the 1,048,576 bytes that the budgets take of a batch, made a message of 25,161,079 bytes, which the collector sent again for 270 seconds and then dropped, with the records of the other users that its batch processor had joined to it (#113).

The collector merges the clients' log records of several users into one push, so one user's batch could fail the push of others, and open a ticket at will.

ADR-0283 keeps the attributes of a client's log record's scope under names that start with `scope.attribute.`, so that Loki keeps them apart from its fields. This record changes that point: Loki writes them on each record of the scope.

The owner decided, asked in the session that builds this change, that a client's log record keeps nothing of its scope, and that a record whose time Loki would refuse is kept at the moment that the collector takes it, with its own time beside it.

The alternatives were:

- **Each record's metadata cut to a length, the scope's among it.** The owner's other choice: the scope's name cut to 32 bytes keeps a logger's name, and makes Loki count up to about 22 times a batch's bytes, against 15.
- **Pushes split by bytes,** with `sending_queue.batch.sizer: bytes`. The exporter drops a record larger than a push, with a warning and no count, so a push must hold the largest record that the collector keeps, about 320,000 bytes, and its count, times the bound, passes Loki's message of 4 MiB.
- **Loki's burst set to take every batch that the budgets let arrive at once,** two windows of each replica of both colors: 480 MiB at the defaults. In a run that the collector sent at once, ten pushes at a time, Loki took more than its 2 GiB of memory and was killed: its limit of ingestion is what bounds its memory, and the collector of the pinned release holds no component that paces a pipeline.
- **Records that Loki would refuse dropped,** where they are kept at their arrival: a client that was offline for an hour would lose what it held.
- **A tenant of Loki's for the clients,** which ADR-0178 decided against, since a managed backend has one.
- **The alert reading the clients' exporters apart.** A record that Loki refused alone would still count as lost where Loki kept the push's others, and a client's batch could still fail a push for others.

## Decision

The collector's pipeline of clients' log records bounds what Loki counts of each record, and sends each batch to Loki as a push of its own, one at a time (CLIENT_TELEMETRY-018 to CLIENT_TELEMETRY-021). It keeps, of a record's resource, its `service.name` and a `service.version` that is a string, cut to its first 32 bytes at a character's end, and nothing of its scope. It drops a record that holds neither a body nor an attribute. It flattens a record's attributes, a map's values under the map's name, as Loki writes them, and an array's items each under its index, drops each whose name, with the prefix of ADR-0283, is longer than 64 characters, cuts each string to 32,768 bytes at a character's end, and keeps none of a record's attributes that are more than 100, or that take more than 61,440 bytes as `name=value` pairs. It cuts a severity's text to 64 bytes, and a line to 262,144 bytes, each at a character's end, once it has written a body that isn't a string as one. It keeps a record's time from 30 minutes before the moment it takes the record to 5 minutes after it, and gives a record outside that window the moment, with the record's own time as `client_time`, and a record of neither time the moment too.

So Loki counts a record at most 15 times the bytes that it takes in its batch, and refuses no record alone. Loki's configuration sets the limits that the collector's bounds stay within, a message of 64 MiB between its distributor and its ingester, and a rate and a burst that take the clients' bound at the default budgets beside the API's own records.

This changes the point of ADR-0283 that its Context names: a scope's attributes are no longer kept. The rest of ADR-0283 holds.

## Consequences

- A batch that the budgets take makes Loki refuse neither one of its records nor its push, and a push holds the records of one user's batch alone. The collector counts a record as failed where Loki refused its push, or didn't answer it, each time the collector sent it: Loki is down, its disk is full, more than the bound arrives, or its limits are lower than the collector's bounds, as a managed backend's may be, where Loki may refuse a record alone and keep the push's others.
- The bound depends on the budgets and on how many replicas forward: a deployment that raises either raises Loki's rate and burst with it, as observability.md works out.
- What a client's log record keeps in Loki changes: no scope; a version of 33 bytes or more cut, one that isn't a string dropped; an array's items each under its index, as `attribute_tags_0`, where Loki kept the array as one entry of JSON, so an array of more than 100 items leaves its record no attribute; of two attributes of one name, the last; a body that isn't a string kept as its JSON, or bytes as hexadecimal, and one that can't be written as JSON as an empty line.
- A line that a client held for more than 30 minutes is shown at the moment that the collector took it, and `client_time` says when the client wrote it.
- The collector spends about 3 microseconds on each record, about three times what it spent, on 2 CPUs, and holds a batch's records while its processors run: 16 batches of the smallest records at once took it 1.7 GiB and up to 8.2 seconds, past the 5 seconds that the API waits, so the API would answer some of them 503, which their clients send again (CLIENT_TELEMETRY-009). Loki took them one push at a time, within 723 MiB.
- Loki's message of 64 MiB lifts the limit of 4 MiB from the API's own pushes too.
- A managed backend's limits are its own: it receives the same bounded records, one batch to a push, through its exporter of clients' telemetry, and a record or a push that it refuses counts as a failure, as with any store.

## Status

Proposed.
