# ADR-0054: Documents may name a few commands for the operator to run on the server

## Context

Every task on the server runs through `just` from a developer's machine (ADR-0051). A runbook still has steps that no task takes: reading what no task shows, such as `docker stats`; freeing disk space, such as `docker image prune` or the removal of the data a restore moved aside; and undoing a restore that failed. Each could become a `just` task, or a document could name the command for the operator to run on the server. A task for each would grow the set of tasks with every such step of a runbook, most of them one command.

## Decision

Every task stays a `just` task, and a runbook or an operations document may also name a command that the operator runs on the server over Secure Shell (SSH): to read what no task shows, to free disk space, or to undo a restore that failed. None of them changes the deployment's settings, secrets or services (OPS-19).

## Consequences

- What changes the deployment's settings, secrets or services stays a task, the same for every developer.
- The operator runs those commands with a shell on the server, which no task needs.
- Review checks that each command a document names for the server only reads, frees disk space, or undoes a failed restore (OPS-19).

## Status

Accepted.
