# ADR-0127: An export lasts 7 days

## Context

An export's archive is a copy of everything its user keeps (ADR-0031). It has to last long enough for its user to download it, on a slow link or after a few days away, and no longer than that need, since for as long as it lasts a second copy of the user's personal data exists beside their account. Lives of 24 hours, 3 days and 30 days were weighed against a week, which is how long GitHub's export of an account's data and Google Takeout's archives last.

## Decision

An export lasts 7 days from the moment it is ready, or from its request while it isn't (ACCOUNTS-022). An expired export answers 404 from the moment it expires, and the hourly job `accounts.expire_exports` deletes it, with its archive's documents (ACCOUNTS-027).

## Consequences

- A user who misses the window requests another export, which the limit of one export in 24 hours allows (ACCOUNTS-021).
- An export whose archive is never built expires 7 days after its request, though the hourly job fails it once 24 hours have passed (ACCOUNTS-027).
- No export serves a user's data for more than a week after it became ready.

## Status

Accepted.
