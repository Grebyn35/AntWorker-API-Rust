# ADR-0073: Optional parts are removed by the comments that mark them

## Context

The template holds optional parts that a fork may not need (ARCH-07). A part reaches into the core: the items of other modules that only it uses, its permissions in the role matrix, its registration in the composition root, its steps in `seed`, and its sentences in the documents. Either the template holds every part and a fork takes out the ones it doesn't keep, or the template holds none and a fork adds the ones it keeps.

The alternatives were:

- A command that adds parts. Their code would live outside the build, compiled and run only by a check that adds them, and their edits to the core would need anchors in the core's files, which are markers again, or patches that go stale as the core changes.
- Cargo features. Only Rust reads them, so the documents, Compose's files, the settings files and the other configuration files would still need comment markers, two mechanisms for one removal, and a fork that keeps a part would keep a feature flag.

## Decision

- The template keeps every part, whose code is compiled, tested and deployed as the template's own (ARCH-07).
- A part owns some files whole, and marks what it adds to other files with a comment that reads `part: <part>`, in the file's own syntax, on the line or around the block that exists only for it.
- A fork deletes the parts it doesn't keep, their files and their marked lines, once, with `just keep` (ADR-0209); until then, `just remove` removes parts.
- In Rust, a marker is a `//` comment alone on its line once rustfmt has formatted the file, and `check-parts` refuses any other, since rustfmt may move a comment that follows code.
- `check-parts` makes each run's removal in memory, in `just checks`, and `check-removable` checks a copy of the repository for each run (ARCH-07).

## Consequences

- The parts that most forks keep are proven by the template's own builds, tests and deployment, never only by a check that adds them.
- One mechanism, a comment in the file's own syntax, marks a part's lines in the code, the documents and the configuration files alike. What a part adds to a file whose format holds no comment, such as a dashboard's JSON, goes in a file of its own.
- No Cargo feature flag selects a part, so a fork that has chosen its parts carries nothing that selects them.
- Every line that exists only for a part carries its marker, and a kept line that holds a part's words fails `check-parts`, so the documents write a part's words on lines of their own.
- What a part adds to a Rust list whose elements are all short goes outside the list, since rustfmt joins such elements onto shared lines.
- `check-parts` builds nothing, so most of what only a build shows of a removal, such as a variable that only the part used, is found by the copies of `check-removable`, on `main`.

## Status

Accepted.
