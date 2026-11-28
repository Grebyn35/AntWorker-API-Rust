# ADR-0168: Audit retention deletes through a view of entries older than 90 days

## Context

An audit log can't grow forever, so a deployment keeps each entry for a time that it sets, and something deletes older entries. Whatever deletes them runs as `app`, the role of the API process, so the question was also what a compromised API process could delete. The Payment Card Industry Data Security Standard, in its requirement 10.5.1, asks that an audit log's history be kept for at least twelve months, the three most recent at hand for analysis.

Three alternatives lost:

- Procedures that run as their owner, `SECURITY DEFINER`, which DATA-07 forbids, and whose every caller would choose the days.
- `DELETE` for `app` on the tables, which lets a compromised process erase the whole history.
- A view whose window is a copy of the setting, which `migrate` stores. It keeps deletion to the retention itself, but adds a mechanism, a setting that `migrate` applies, and applies a change only at the next migration.

## Decision

- Each audit log keeps an entry for `AUDIT_RETENTION_DAYS`, from 90 to 3,650 days, 365 by default, and the hourly job `audit.expire_entries` deletes older entries (AUDIT-011).
- It deletes through the view `deletable_audit_entries`, which `owner` owns and which shows only the entries recorded more than 90 days ago, on which `app` holds only `SELECT` and `DELETE`; on the tables of entries, `app` holds only `INSERT` and `SELECT` (AUDIT-005, DATA-19).
- The 90 days of the view are the setting's floor, so a deployment's retention never asks to delete an entry that the view keeps (audit spec, "Retention").

## Consequences

- The database keeps `app` from deleting an entry recorded in the last 90 days other than through the foreign keys of a user's or a workspace's deletion.
- A compromised API process can delete, beside those, the entries older than 90 days that a longer retention still keeps.
- A deployment changes its retention through the setting alone, with no migration.
- The default keeps the twelve months that the payment card standard asks for, and the floor keeps the three that it asks to have at hand.

## Status

Accepted.
