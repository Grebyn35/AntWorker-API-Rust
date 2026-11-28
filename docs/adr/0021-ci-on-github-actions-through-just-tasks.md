# ADR-0021: CI on GitHub Actions, through `just` tasks

## Context

Every change must pass the same checks wherever they run, and what ships must be exactly what the checks tested. A pipeline whose steps hold their own commands drifts from what a developer can run on a machine of their own. One that builds the image again for each stage publishes an image that no stage tested. One that takes its tools from the runner's image builds with whatever that image holds that day.

Two alternatives were set aside:

- One workflow whose steps run their own commands: none of its checks runs outside CI, and the file grows with every check.
- Another CI service, or Renovate for dependency updates: GitHub Actions fits a repository hosted on GitHub, its container registry, and keyless signing through the tokens that GitHub issues to a run, and Dependabot needs no app installed (architecture §10).

## Decision

- Every CI step that builds, checks, publishes or releases runs a `just` task, and the workflows only orchestrate: `ci.yml` for pull requests and `main`, and `scheduled.yml` for scheduled jobs (OPS-10). `just ci` runs CI's checks on a developer's machine, but the smoke test of a new clone, as [ci.md](../operations/ci.md#the-pipeline) says.
- The recipes of the justfile that run on Linux and macOS, and the deployment's shell scripts, pass shellcheck (CODE-07).
- Each run builds each image once, for both platforms, with its software bill of materials (SBOM) and its provenance. Every later step scans, boots, tests and publishes those digests, and a release tags and signs them, so nothing is rebuilt (OPS-12).
- The toolchain, the actions, the images, the tools that the tasks use and the runner are pinned, as CODE-01 and OPS-11 say. Dependabot proposes updates to the pins it reads (OPS-11).
- A RustSec advisory against a dependency, and a vulnerability of the image that has a fix and is rated high or critical, fail CI (SEC-15).
- `docs/operations/ci.md` lists the checks required for merging, and says how to require them (OPS-10).

## Consequences

- A check that fails in CI runs on a developer's machine through the same task.
- The image that ships is the one that was tested, at the cost of carrying digests from job to job.
- A pin moves only in a change that CI checks, and Dependabot's updates arrive as pull requests to review.
- Moving to another CI service rewrites the workflows, while the tasks stay as they are.
- A repository made from the template doesn't inherit the checks that its merges require, so its pull requests wait for them only once it requires them, as ci.md says how.

## Status

Accepted.
