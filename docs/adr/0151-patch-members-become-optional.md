# ADR-0151: A patch's members become optional once a resource has two

## Context

A `PATCH` takes a JSON Merge Patch (RFC 7396), and its request type may require a member while that member is the resource's only editable one, as a rename requires `name` (ADR-0088). A resource may later gain a second editable member. A patch that required both would refuse a client that changes one, so each member becomes optional, and a patch may then name none, which RFC 7396 reads as a change of nothing. The question was whether `/v1` lets a required member become optional (API-18), and so whether the template had to make every member optional from the start.

Two alternatives lost:

- Every member optional from the start, in the template's patches and in the one that `just new-module` writes. Each would need an empty patch specified and tested, which no client needs.
- API-18 read so that a required field never becomes optional. It would keep every resource of a final release at the members it could edit then.

## Decision

- A request type requires its only editable member (ADR-0088).
- A resource that gains a second editable member makes each member of its patch optional, and a patch that names none then changes nothing and answers the resource as it stands. The guide to adding a module gives the step.
- API-18 counts a request that is taken where it was refused as growth within `/v1`, such as one without a field that was required and is optional now.

## Consequences

- A patch has no empty form to specify or test while its resource has one editable member.
- A client built against `/v1` keeps working when a resource gains a member: every request it sends is answered as before.
- The optional members, and the specification and tests of the empty patch, come in the change that adds the second member.

## Status

Accepted.
