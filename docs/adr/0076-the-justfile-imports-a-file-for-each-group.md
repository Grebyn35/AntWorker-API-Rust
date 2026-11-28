# ADR-0076: The justfile imports a file for each group of tasks

## Context

A justfile that holds every task a developer and CI run outgrows the 500 lines that CODE-08 gives a file. The rule keeps each file one that a reader can hold in mind, whatever its language, and the server's tasks are split by task for it (ADR-0074).

The alternative was to leave the justfile out of CODE-08, as a file of another kind. The rule's reason holds for it as for any other file, and a developer looking for a task would still read one long file.

## Decision

The justfile holds its settings, its variables and the tasks that run the others, and imports the rest from `just/`, where `just/<group>.just` holds the tasks of one group that `just --list` shows, with the private tasks they run. The justfile and each file it imports hold at most 500 lines (CODE-08), and `check-layout` checks that each file of `just/` holds the tasks of its group, and the justfile only tasks that run others.

## Consequences

- A developer finds a task by its group, in the file named after it.
- `just` runs an imported task in the justfile's directory, with its variables, so a task reads the same wherever it is written.
- A new task goes into the file of its group, and the justfile takes only a task that runs others.

## Status

Accepted.
