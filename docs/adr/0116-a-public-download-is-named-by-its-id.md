# ADR-0116: A public download is named by its ID and its kind's extension

## Context

A public file's download gives none of its own name (ADR-0115), and a browser saves a download under the name that `Content-Disposition` gives, or else makes one. Given no name, Chrome and Firefox take the path's last segment, the file's ID, and add an extension of their own for the media type: Firefox adds none for `text/plain`, and both take a Word, Excel or PowerPoint file's from the platform's own types, so the saved file's extension varied by browser and platform.

The alternative was to give no name, with those results.

## Decision

A public file's download names it by its ID and its kind's first extension in the files spec's Accepted kinds, such as `<id>.jpg`, which tells no one more than its path and its `Content-Type` do (FILES-023, the files spec's Downloading). An avatar's and a workspace's picture's downloads name theirs the same way (FILES-024, FILES-027).

## Consequences

- A browser that keeps the name it is given, as Chrome and Firefox do, saves a public file with its kind's extension.
- The file's own name stays with those who may read it.
- A kind's first extension in the list is part of what a public download answers, so reordering a kind's extensions changes the names under which its files are saved.

## Status

Accepted.
