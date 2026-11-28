# ADR-0086: The tasks bound what they leave on the machine

## Context

The tasks that a developer and CI run leave things on the machine that runs them: the end-to-end tests' servers, which nothing removes once a process that started them is killed; the local registry's store, which grows with each build pushed to it; the images of earlier builds under test, pulled from it; BuildKit's cache; and the build directory, in which Cargo removes none of the artifacts of earlier dependencies and settings. Left alone, they grow until someone removes them by hand, and a machine that runs the tasks every day fills its disk within days.

The alternatives were:

- Servers that go when their test's process ends, which a process killed outright can't arrange.
- A garbage collection of the registry's store, which needs the registry read-only meanwhile, and must keep each platform's manifest that a tagged index names; a registry that keeps its store in memory, which holds that memory between runs; or removing every image pulled from the registry, so that each run pulls the unchanged ones again.
- One build directory that the copies of the repository that checks make share, in which Cargo takes one copy's build of a workspace crate for another's, since it hashes a workspace's crates by their paths within the workspace.
- Removing the artifacts that no build has read for days, which needs access times that not every system keeps, and the names of Cargo's fingerprints, which Cargo doesn't promise; or Cargo's own collection of a build directory, which isn't stable.

## Decision

What the tasks leave stays within a bound, however many times they run (OPS-21):

- A run of the end-to-end tests, or of `just load-test`, holds the machine through a lock on a file in the system's temporary directory, and before it starts a container, removes those that an earlier run left, which each container started in the background is labelled for ([ci.md](../operations/ci.md)).
- Such a run empties the registry before it pushes the images under test, then removes every other image that earlier runs pulled from it.
- `just image` leaves BuildKit's builder at most 10 gigabytes of cache.
- Each task that builds the API's code into the build directory of the dev and test profiles first removes that directory once it holds more than 40 gibibytes.

## Consequences

- What these sources leave on the machine stops growing with the number of runs, without a cleanup by hand.
- A run of the end-to-end tests or of the load test fails at once while another run of either holds the machine.
- Each run pushes the images under test afresh, and a build that follows the removal of its directory starts from nothing.

## Status

Accepted.
