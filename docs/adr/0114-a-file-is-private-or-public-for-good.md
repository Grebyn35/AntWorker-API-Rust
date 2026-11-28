# ADR-0114: A file is private or public for good

## Context

A product shows some of its users' files to people who aren't signed in, such as the images of its own pages, or of an email, so a file needs a download that takes no credential. That raises who may make a file public, and what a visitor's downloads count against.

The alternatives were:

- a permission of its own to publish a file, which keeps nothing from a member who can download the file and pass it on, and which a route that checks two permissions would need;
- public downloads counted in the IP limit's `ip` bucket, where a page of many images would use up a visitor's sign-in and every other request.

## Decision

A file is private or public, as its upload chooses, and stays so (FILES-020). Whoever may upload a file may upload a public one: in a workspace, `files.upload` covers both. Anyone downloads a public file under `/v1/public/`, by its ID, with no credential, and shared caches may keep it for 5 minutes (FILES-023). Each public download counts in the IP limit's bucket of its own, `public` (PLATFORM-082, ADR-0011). Its download names it as ADR-0116 says, and never by its own name (ADR-0115).

## Consequences

- A member who may upload publishes a file without an admin, and the owner and admins can delete what a member published, as they delete any file (FILES-010).
- A public file stays in shared caches for up to 5 minutes after its deletion.
- A public file's path is known only to those it was given to: its ID is a UUIDv7, whose random bits no one guesses at the rate that the `public` bucket allows.
- A page that shows many public images uses up the `public` bucket, never the one that a visitor's sign-in counts in.

## Status

Accepted.
