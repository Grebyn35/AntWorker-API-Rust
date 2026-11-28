# ADR-0109: An image is stored as its bytes came, never written anew

## Context

An image that a user uploads is shown to others by their browsers' and their clients' decoders. The cheat sheet on uploads of the Open Worldwide Application Security Project (OWASP) suggests writing each image anew on the server, beside the check of its signature. Writing it anew would drop what a crafted image carries for a flaw in a viewer's decoder, and a photo's metadata, such as where it was taken. It would also cost a decode and an encode of each upload, lose quality in every JPEG and in every lossy WebP, lose a WebP's animation, and give its viewers other bytes than its uploader sent. Level 2 of the Application Security Verification Standard (ASVS) asks only that a file's contents match its kind (requirement 5.2.2), which the kinds' checks do (ADR-0095), and the scan stops the known exploits (ADR-0107).

The alternative was to decode each image and write it anew before storing it.

## Decision

An image is stored as its bytes came, never decoded and written anew on the server (the files spec's Accepted kinds). The API reads no image's dimensions, since it never decodes one. A fork whose product shows its users' photos to strangers adds the rewrite to its image kinds' check.

## Consequences

- Whoever downloads an image receives the bytes that its uploader sent, at their quality, with a WebP's animation.
- A photo keeps its metadata, where it was taken among it, for whoever can download it.
- A crafted image that the check, the scan and the download's headers leave is left to the viewers' own updates, and to the scanner's signatures of known exploits.
- A client shrinks an image to the size it shows before it sends it, since the API resizes none.

## Status

Accepted.
