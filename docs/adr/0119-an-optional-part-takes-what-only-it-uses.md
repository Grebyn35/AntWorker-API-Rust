# ADR-0119: An optional part takes what only it uses, its dashboard and its records

## Context

A removal deletes the files that a part owns whole and the lines that carry its marker (ARCH-07). Making `files` removable showed three kinds of thing that neither held well. Uploads needed mechanisms of `platform` and of other modules that nothing else used. A dashboard's JSON holds no comment for a marker, so a part's panels in a shared dashboard couldn't go with the part. And the records of the migration workspace cited a part's IDs and linked its spec, which a removal left pointing at nothing.
Those mechanisms were the bucket's client, the scanner's, signed URLs, the extractor of an upload's body, `Authorize::check`, and the proof of a signed URL's session in `auth`. <!-- part: files -->

The alternatives were:

- keeping such mechanisms in every fork, for a module that might want them, which leaves a product without the part with code that no route uses, and settings for services that it doesn't run;
- a removal that edits JSON, which would need a second kind of marker;
- a docs check that resolves no link or ID of the migration workspace, which would lose that check in the template too.

## Decision

- A part takes the items of `platform` and of other modules that only it uses, in files that it owns whole where an item is one, and otherwise on marked lines (ARCH-07). A part that adds routes of its own to a module owns their handlers, and the service functions and queries that only those handlers call, in files of their own (ARCH-03).
- A behavior of another module's spec that exists only for a part carries the part's marker, so a test of it may live in the part's files, and `check-parts` refuses such a test whose behavior's row the part doesn't mark (ARCH-07's Check).
- A part's dashboard panels go in a dashboard that it owns whole, which the overview reaches by the tag `area` that each area's dashboard carries (OBS-13).
- While the migration that builds the template runs, what exists only for a part in its workspace, such as its reviews, carries the part's marker, so a removal deletes it with its links and IDs, while the search for the part's words leaves the workspace out (ARCH-07).

## Consequences

- A fork without a part keeps no code, setting or service that exists only for it.
- What several parts use is the core's (ARCH-07), so a mechanism that a second part or module comes to use moves out of the first part's files.
- The overview links to the areas' dashboards by their tag, naming none of them, so it leaves no link behind when a part's dashboard goes.
- While the migration runs, the docs check resolves the links and the IDs of its workspace where DOC-12 says, in the template and in each removal's copy.

## Status

Accepted.
