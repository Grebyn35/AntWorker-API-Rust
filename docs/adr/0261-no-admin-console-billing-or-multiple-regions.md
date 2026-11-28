# ADR-0261: No admin console, billing or deployment across regions

## Context

Products built on a workspace skeleton often add a console for their operators, billing for their customers, and a deployment that spans several regions. Each of those is large, and each is shaped by the product: what a console shows, what billing charges for, and where data may live differ from one product to the next. A template that chose them would make the choices for every fork, or carry code that most forks remove.

## Decision

The template holds no admin console, no billing and no deployment across regions. Its reference deployment runs on one server (ADR-0015, ADR-0020), and its replicas share one Postgres (OPS-08).
What the API offers for administering a deployment is the `superadmins` module (ADR-0062), whose routes a client may build a console on. <!-- part: superadmins -->

## Consequences

- A fork that needs any of the three builds it as a module or a service of its own, on the contract and the rules that the template keeps.
- The rules and the reference deployment assume one region: a fork that spans several decides how its database and its object storage replicate, which no rule of the template settles.

## Status

Accepted.
