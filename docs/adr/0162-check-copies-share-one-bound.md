# ADR-0162: The checks' copies share one bound, and build without incremental compilation

## Context

Some checks change a copy of the repository as a fork does, then run `just checks` on it, each copy in a build directory of its own. Each build directory has a bound of its own, 40 gibibytes (ADR-0086), and bounds of each copy alone let what the copies hold together grow with every copy, far beyond what a developer's disk holds. Measured on one copy's builds, the caches of incremental compilation took a copy's build directory from 3.7 gigabytes to 8.3 in two runs. They shortened a run by at most 3.9 minutes of 12.1, when the copy's sources were those of its last run, and lengthened by 1.4 minutes a run whose build directory held no cache yet, as every run on CI does.

Four alternatives lost:

- A bound for each copy alone, whose sum grows with every copy.
- One bound that counts the repository's build directory too, under which a check of the copies would remove the build that the developer works in.
- Copies that keep incremental compilation, whose caches roughly double what a copy's build holds, for the saving above.
- A copy's build removed when its run ends, after which every run builds the dependencies again.

## Decision

- Before a check makes a copy of the repository, as `check-new-module` and `check-rename` do, it removes the copies made longest ago, each with its build directory, while the copies hold more than 60 gibibytes together, the one it is about to make going last (OPS-21).
- `check-removable`'s copies, one for each of its runs, count against the same bound. <!-- part: removal -->
- A copy builds without incremental compilation (OPS-21).
- Each build directory, the repository's or a copy's, keeps its own bound of 40 gibibytes, which the tasks that build there apply (OPS-21, ADR-0086).

The 60 gibibytes were set from what a copy's build holds until its dependencies change, 3.7 gigabytes, with room in each for what such changes add, half a gigabyte to one a change.

## Consequences

- What the copies hold together stays within one bound, however many checks make them.
- The bound counts the copies alone, so a check of the copies leaves the build that the developer works in.
- A check may remove an older copy, whose next run then builds again from the start, its dependencies among it.
- A copy's run takes longer than it would with incremental compilation when its sources haven't changed since its last run, and a first build, as on CI, takes less.

## Status

Accepted.
