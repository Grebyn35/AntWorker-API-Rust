# ADR-0196: What a user uploads is bounded by the day, not by a total

## Context

An upload holds at most `FILE_MAX_BYTES`, and nothing else bounded what an account stores: the user limit and that setting alone allowed, at their defaults, 300 uploads of 10 MiB a minute, each of which the scanner reads and the bucket stores. Requirements 2.1.3 and 2.4.1 of the Application Security Verification Standard (ASVS) ask for documented business limits, per user and across the application, and for a control against automated calls that create garbage or use up what a deployment pays for.

The alternatives were:

- a cap on each user's and each workspace's total, which a client would show as used and left: how much a customer stores is a product's pricing, which differs between forks, and a fork that sells storage would replace where the cap comes from;
- a count of a day's uploads, which bounds their bytes only through the largest file, and refuses a user's many small ones.

## Decision

Once the API has read an upload's whole body, it counts the body's bytes in its user's budget of uploads, `UPLOAD_USER_BYTES_PER_DAY`, in windows of 24 hours, and an upload that takes the count past the budget answers 429 and stores nothing (PLATFORM-093). Nothing caps the total that a user's own files or a workspace's hold ([the allowance](../spec/files.md#the-allowance)). The budget is one of the core's buckets that count bytes (PLATFORM-089).
The telemetry proxy counts in such budgets too, so they are the core's, as what several parts use is. <!-- part: client_telemetry -->

## Consequences

- An account's uploads, however it automates them, hand the scanner and the bucket at most the budget in a window.
- A user who uploads more than the budget in a day waits for the window to end, whatever their files hold.
- A workspace's files grow by what its members' budgets let each of them upload, and a product that sells storage adds its own cap.

## Status

Accepted.
