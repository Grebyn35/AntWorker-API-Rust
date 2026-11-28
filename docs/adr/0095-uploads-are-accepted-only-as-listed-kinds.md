# ADR-0095: Uploads are accepted only as listed kinds, checked by their bytes

## Context

A file that a user uploads is served back from the API's origin to others, whose browsers and clients open it by its type. Storing any type, as its client declares it, would let a client store a document whose scripts a browser runs, such as one of Scalable Vector Graphics (SVG) or HTML, or bytes of one format under another's type. Level 2 of the Application Security Verification Standard (ASVS) asks, of every accepted file, that its extension be an expected one and its contents match its kind (requirement 5.2.2), and that the documentation give each upload's types and extensions (5.1.1).

The alternative was to accept any type and store it as the client declared it.

## Decision

An upload is accepted only as one of the kinds that the files spec's Accepted kinds lists, each with its extensions, the media type it is stored with, the check of its bytes, and whether a browser shows it in place (FILES-003). The kind comes from the name's extension and the bytes alone: the body is sent as `application/octet-stream`, so the type that a client declares plays no part (ADR-0096). The list holds images, PDF, Word, Excel and PowerPoint documents, and kinds of text, and the Word, Excel and PowerPoint kinds are read from their ZIP archive's central directory, with nothing decompressed. SVG and HTML are left out, and so is a format that a check can't tell from other bytes.

## Consequences

- A file whose extension and bytes don't agree on an accepted kind is refused, and nothing is stored.
- The API never decompresses a file itself; the scanner unpacks what it scans (ADR-0107).
- A fork adds a kind as one row of the list, in `model/kinds.rs`, with its check, and can accept only a kind whose bytes it can check.
- Each kind's media type comes from the list, so every download documents its type from it.
- An avatar and a workspace's picture take the image kinds alone, found from their bytes (ADR-0121, ADR-0149).

## Status

Accepted.
