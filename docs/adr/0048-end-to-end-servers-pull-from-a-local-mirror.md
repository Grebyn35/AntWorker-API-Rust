# ADR-0048: The end-to-end tests' servers pull Docker Hub's images from a local mirror

## Context

The end-to-end tests deploy the reference deployment to servers of their own, each Docker in a container, which pull the images of the deployment's services and tools as a real server does. Pulling them from public registries while the tests ran made each test depend on registries outside the run, and on the pulls that Docker Hub allows an address without a login, which a runner's address may have used up.

The alternative was to keep those pulls, and to let a test fail when a registry outside refuses one.

## Decision

The tests' servers pull every image of Docker Hub's from `mirror`, a registry that Compose runs, which their Docker takes as its mirror of Docker Hub, and they can't reach Docker Hub themselves. `mirror` has no upstream: before the tests run, `just e2e` fills its store, for the machine's platform, with the images that the deployment's Compose files, the import into a managed Grafana and the tests' stand-ins name, through `mirror-fill`, a cache of Docker Hub that runs only while the store is filled (ci.md; TEST-06). The API's image and the deployment's Postgres come from another registry that Compose runs, into which the tests push them.

## Consequences

- No test reaches a registry outside: Docker Hub's limit fails the fill, before the first test, and a rerun of the failed jobs tries again.
- An image that a test pulls and the fill didn't fetch fails the test, rather than reaching Docker Hub.
- The fill fetches one platform's images of each index, not every platform's.
- Each `verify` job keeps the store in GitHub's cache, so it asks Docker Hub for the images only when the cache holds no store for its list, as after an update of a pin.

## Status

Accepted.
