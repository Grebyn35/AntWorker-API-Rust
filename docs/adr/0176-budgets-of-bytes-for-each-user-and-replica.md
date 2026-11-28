# ADR-0176: Budgets of bytes for each user and replica bound clients' telemetry

## Context

What a user's clients send through the telemetry proxy reaches the deployment's stores, so what one account can send, and what every account together can, such as the accounts that one person registers, needs a bound. A count of requests bounds no volume, since one batch may hold up to 1,048,576 bytes, so the bound counts bytes. The API's rate limits count in buckets in the database that every replica shares.

The alternatives:

- One budget for the whole deployment, in the database: one row that every batch of every user would update, each waiting for the last one's commit.
- A token bucket in each replica's memory: a second kind of limit, with a refill and a clock of its own.
- Limits in the stores alone, such as tenants of Loki and of Tempo with limits of their own, which a managed backend doesn't give a deployment.
- A count of requests, which bounds no volume.

## Decision

- A user's clients send at most `CLIENT_TELEMETRY_USER_BYTES_PER_MINUTE` bytes of batches in a window of 60 seconds, counted once inflated, in a budget that counts for the user's ID, so every replica shares it (CLIENT_TELEMETRY-007).
- Each replica forwards at most `CLIENT_TELEMETRY_REPLICA_BYTES_PER_MINUTE` bytes, for every user together, in a budget of its own in the database, counted for an ID that the replica draws as it starts (CLIENT_TELEMETRY-008).
- A budget is a bucket whose limit is in bytes: a refused batch stays counted, as a refused request does, and a 429 names its budget with the quota unit `content-bytes` of the draft standard of rate-limit headers (PLATFORM-089).
- Each setting is at least the largest batch, so no batch is larger than a whole window (client_telemetry spec, "The budgets").
- A count that fails fails the request, as a rate limit's does (platform spec, "Rate limits").

## Consequences

- No budget is one row that every batch of the deployment waits on: a replica's row is updated only by the batches that the replica reads.
- The deployment forwards at most a replica's budget in each window of each replica that it runs, and a replica that starts again starts a new budget.
- Budgets bound what the clients send whichever store takes it, a managed backend's among them.
- An exporter that a budget refuses waits for `Retry-After` before it sends again, since the window refuses what comes after a refused batch too.

## Status

Accepted.
