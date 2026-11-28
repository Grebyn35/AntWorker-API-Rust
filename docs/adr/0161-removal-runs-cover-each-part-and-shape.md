# ADR-0161: Removal runs cover each part, each shape, and every part at once

## Context

`check-removable` proves that a copy of the repository passes the checks once a run's parts are removed (ARCH-07), and each run is a job of CI of its own, on `main`, which builds a copy of the repository. A fork may keep any set of the optional parts, so a run for each set would prove every fork, but the number of sets nearly doubles with every part. What several parts use, such as the declaration of an event, raises a second question: a marker deletes a line with its part, so such a line is either the core's or goes with one of them.

Two alternatives lost:

- A run for each set of parts that a fork can keep, whose number grows with every part, each run a job of its own.
- A marker that keeps a line while any one of several parts stays: a second kind of marker, for the sake of a few lines such as one event's declaration.

## Decision

- The runs, which `crates/xtask/parts.yaml` lists, are one that keeps every part, one for each workspace shape, which removes those of the parts that give a product its shape that the shape leaves out, one for each part that no shape's run removes alone, which removes that part, and one that removes every part that one fork can remove at once, so the lines that several parts mark are removed together too (ARCH-07). One more removes those same parts with `just remove`, which keeps `removal`.
- `check-parts` makes each run's removal in memory, in `just checks`, and CI's `removable` job runs each one on a copy (ARCH-07).
- What several parts use is the core's, and stays in a fork that removes each of them: one whose kept parts add no member through a request keeps `membership.created` in its event catalog, which nothing publishes there (ARCH-07).

## Consequences

- Each part's removal alone, each shape's and the largest are proven by CI on `main`, and a new part adds a run that removes it alone, where no shape's run does, rather than doubling the runs.
- A fork that makes a removal that no run makes proves it with its own `just ci`, which the guide to starting a product has it run before it commits.
- A fork can carry a declaration that nothing uses, such as an event that nothing publishes, where every part that used it went.
- One kind of marker stays: each marks one part.

## Status

Accepted.
