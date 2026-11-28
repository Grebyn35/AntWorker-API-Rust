# ADR-0216: Test servers pull Docker Hub's images from a registry without an upstream

## Context

The end-to-end tests deploy the reference deployment to servers of their own, whose Docker pulls the images of Docker Hub that the deployment runs, and no test is to reach a registry outside the machine (TEST-06). Docker Hub limits the pulls that an address makes without a login, and a job that asks Docker Hub for every image on each run can meet that limit before its first test. A cache of Docker Hub, as the servers' mirror, still asks Docker Hub while the tests run: a server's Docker looks up a tag beside an image whose index lists attestations, which a cache passes on to its upstream.

Two alternatives were considered:
- A login for the pulls, a secret that each fork would have to add.
- The cache as the servers' mirror, with its store kept between runs. The store grew with every pin that moved, and the cache still asked Docker Hub during the tests.

## Decision

The servers pull Docker Hub's images from `mirror`, a registry without an upstream that serves what its store holds. `just e2e` fills the store through `mirror-fill`, a cache of Docker Hub that runs only for the fill ([ci.md](../operations/ci.md#checks-that-exist)).

A run fills the store only when the store doesn't name the run's platform and list of images as what filled it, and empties it first, so the store holds one list's images (OPS-21). CI's `verify` jobs keep the store between runs, in GitHub's cache, under that platform and list.

## Consequences

- A job asks Docker Hub for the images only when GitHub's cache holds no store for its list, as after a pin of one of them moves.
- A server's request for an image reaches no registry outside the machine, since `mirror` has nowhere to send it.
- A job that does ask can still meet Docker Hub's limit, and fails before its first test, to be run again, as ci.md says.
- The mirror's store stays the size of one list's images, on a developer's machine as on a runner.

## Status

Accepted.
