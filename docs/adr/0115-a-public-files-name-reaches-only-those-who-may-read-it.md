# ADR-0115: A public file's name reaches only those who may read it

## Context

A file's name is text that a user writes, so it is personal data, which the API gives only to those who need it (ADR-0007). A public file reaches anyone who holds its public download's path (ADR-0114), and those people needn't learn its name. The members who manage the file in its workspace, and the user whose own file it is, read it through the same routes as any private file, in its lists, its reads and its downloads, where the name is how they tell their files apart.

The alternative was to give a public file's name on no route at all, which would withhold it from the very members who manage the file.

## Decision

A public file's own name reaches only those who may read the file: its workspace's members with `files.read`, or the user whose file it is, in its lists, reads and downloads, as any file's does. Its public download, which anyone may make, gives none of it (SEC-11, FILES-023), and names the file as ADR-0116 says.

## Consequences

- Those who may read a public file list it, search for it and download it by its name, as they do any file.
- Whoever holds only a public file's path learns its ID and its kind, and nothing of its name.
- SEC-11 states the rule, beside the headers with which every uploaded file is served.

## Status

Accepted.
