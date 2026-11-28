# ADR-0063: Every user may add a second factor, rather than having to

## Context

The security bar was Level 2 of the Application Security Verification Standard (ASVS) of the Open Worldwide Application Security Project (OWASP), with no version named (ADR-0026). Version 5.0.0 makes requirement 6.3.3 a requirement of Level 2: every user signs in with more than one factor, and an application that relaxes it documents its rationale and a comprehensive set of mitigating controls. Nothing in the plan built a second factor.

The alternative was to require one of every user. It would keep a product's users from signing in until they set one up, which most products don't ask of them, so most forks would remove a requirement that the template had set: the wrong default.

## Decision

- The security bar is Level 2 of version 5.0.0 of ASVS, but for the requirements that it leaves out. One is 6.3.3: every user may add a second factor, so a product's users can sign in without setting one up (the security rules' introduction).
- The threat model's "Second factors" records the rationale, and the controls that stand in for the requirement, each in its home.
- Every superadmin must have a second factor (SUPERADMINS-005). <!-- part: superadmins -->

## Consequences

- A user who adds no second factor is protected by the controls that the threat model lists, such as the sign-in limits and a password that is refused when breached.
- A deployment whose product needs the requirement in full can require a second factor of every user (ADR-0133).
- The map of the bar's requirements, `docs/operations/asvs.md`, lists 6.3.3 as relaxed.

## Status

Accepted.
