# ADR-0208: The template repository is public while it is built, and private after

## Context

A product starts from the template through GitHub's "Use this template", on the template repository's page. Who may do so follows from the repository's visibility and its license. The repository has no license, so another developer who reads its code while it is public may not build on it.

While the template is being built, CI runs on its repository many times. GitHub runs a public repository's jobs on its standard runners for free, with twice the processors that a private repository's runners have, and a private repository's jobs out of a monthly allowance of its owner's account. GitHub also offers its private reporting of vulnerabilities to public repositories alone.

The alternatives were:

- a private repository at once, which takes every run of CI out of that allowance, on the smaller runners;
- a public repository for good, whose code another developer may build on only under a license, which the repository doesn't have;
- a separate template repository, which each release would copy into;
- in a private repository, reports of vulnerabilities as issues, which every person with access reads before a fix.

## Decision

This repository is the template repository. It is public while the template is being built, and private once it is complete, marked as a GitHub template repository, so that only the people given access start a product from it. Once it is private, `SECURITY.md` names an email address for reports of vulnerabilities in place of GitHub's private reporting.

## Consequences

- The many runs of CI that building the template takes cost nothing, on the larger runners.
- While it is public, anyone may read the template, and nobody else may build on it.
- Once it is private, its CI runs on a private repository's runners, which have fewer processors, and its runs count against the allowance.

## Status

Superseded by ADR-0265.
