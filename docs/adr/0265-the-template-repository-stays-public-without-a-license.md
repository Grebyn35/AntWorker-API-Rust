# ADR-0265: The template repository stays public, without a license

## Context

ADR-0208 planned for the template repository to turn private once the template was complete, so that only the people given access start a product from it. Once it was complete, what that costs could be measured. One push to `main` ran 25 jobs, which took 371 minutes of runners' time together, 55 of them on arm64 runners. A product that has chosen its parts runs the jobs that took 173 of those minutes, and a pull request the seven that took 138. GitHub runs a public repository's jobs for free on the runners that the workflows name. It takes a private repository's out of an amount that the plan of its account includes each month, on runners of half the processors. At what GitHub's pages on the billing of Actions gave then, 12 dollars a month on the Free plan, and 0.006 dollars for a minute of a Linux runner on amd64 and 0.005 on arm64, that amount covers at most five such pushes, after which an account with no payment method has its use of the runners blocked.

GitHub's page on its private reporting of vulnerabilities names public repositories alone, so a private repository's `SECURITY.md` would name an address of its owner's.

Who may build on the template follows from its license, and it has none (owner question Q1 of the coverage map).

The alternatives were:
- the private repository that ADR-0208 planned, whose owner pays for its runs or goes without them;
- a public repository under an open-source license, under which anyone may build on the template. The owner hasn't chosen one.

## Decision

The template repository stays public, and has no license. Anyone may read it, and nobody but its owner may build on it, until the owner gives it a license or makes it private, each of which stays theirs to do at any time. `SECURITY.md` goes on naming GitHub's private reporting of vulnerabilities, and the owner marks the repository as a GitHub template repository, as ADR-0208 planned. No release waits for a license.

This supersedes ADR-0208.

## Consequences

- CI stays free, on a public repository's runners, however often `main` is pushed.
- A report of a vulnerability reaches the owner in private, and no file names an address of theirs.
- Anyone may read the code, the rules, the threat model and the repository's history.
- Anyone may open an issue or a pull request, as on every public repository. One that suggests a change is read as time allows, since one person maintains the template (ADR-0183), and none is promised an answer or a merge.
- Nobody else may build a product on the template while it has no license, which stays owner question Q1.
- GitHub's terms give a contribution the license of its repository only where the repository gives notice of one, so what a pull request to this one holds comes under no stated terms, and merging it as it is would bring in code under none.
- A product made from the template may be private, and its runs then draw on its own account's amount, as [ci.md](../operations/ci.md#a-private-repositorys-runner-time) says.

## Status

Accepted.
