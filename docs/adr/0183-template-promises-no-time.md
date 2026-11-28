# ADR-0183: The template promises no time for answers, fixes or updates

## Context

Requirements 15.1.1 and 15.2.1 of the Application Security Verification Standard (ASVS), whose Levels 1 and 2 are the security bar, ask for documented time frames within which a vulnerable component is fixed or updated, and SEC-17 asks `SECURITY.md` to say what response someone who reports a vulnerability can expect. One person maintains the template, as time allows.

The alternative was time frames of the template's own, such as an answer within 7 days and a fix within 30. They would bind one maintainer for as long as the template is published, whatever its license comes to be, and a product built on a fork, with users of its own, would still have to set its own.

## Decision

The template promises no time: not for an answer to a report of a vulnerability, not for a fix, and not for the update of a component that has one. `SECURITY.md` says that the template is maintained on a best-effort basis, and a product built on a fork replaces it with its own policy (SEC-17).

What a requirement of the bar asks an organization to decide and to keep to, such as those time frames, is the product's to decide. The map of the requirements, `docs/operations/asvs.md`, marks the row of each such requirement "A product's", and says there what the template gives a product to keep its decision with, such as an advisory that fails CI the day it is published, the weekly scan of the released images, and the weekly list of the third-party images' vulnerabilities (ADR-0200).

## Consequences

- On these requirements, the template gives a fork what meeting them takes, and doesn't meet them itself.
- A product that has users sets its own time frames, and the checks and scans that the template runs are what it keeps them with.
- Someone who reports a vulnerability in the template learns that no answer is promised within a set time.

## Status

Accepted.
