# ADR-0074: The server's tasks stay in sh, split by task

## Context

The reference deployment's tasks on its server, such as a deploy, a backup and a restore, run as a script for any shell of the Portable Operating System Interface (POSIX), `deploy/deploy.sh`. One script holding every task outgrows what a reader can hold in mind, and in `sh` every variable is global, so a function that assigns one that the script's top level sets changes what the rest of the script reads, a fault that one of its functions had.

The alternative was moving the tasks into Rust. It would need a binary on the server, and a rewrite of what the end-to-end suite proves deploy by deploy, for a gain that a split of the script and a check of its functions give most of.

## Decision

- The tasks stay in `sh`, and each script under `deploy/` holds at most 500 lines. `deploy.sh` dispatches the tasks, and sources the files of `deploy/tasks/`, which hold their code, split by task (CODE-08, [deploy.md](../operations/deploy.md)).
- `check-shell` runs shellcheck on each script together with the files it sources, and refuses a function, of a script or of a file it sources, that assigns a variable that the script's top level sets (CODE-07).

## Consequences

- The server runs its tasks with no binary of their own, and the end-to-end suite keeps proving the scripts that run there.
- A reader opens the file of the task they change, rather than one script of every task.
- The tasks keep the pitfalls of `sh`, such as a quoting slip, against which shellcheck and the rest of CODE-07 stand.

## Status

Accepted.
