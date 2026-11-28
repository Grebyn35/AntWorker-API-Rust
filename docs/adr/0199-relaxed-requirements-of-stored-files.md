# ADR-0199: The security bar's relaxations in the part that stores files

## Context

The security bar leaves out the requirements of the Application Security Verification Standard (ASVS) that the reference deployment can't meet on one server or with the tools it runs, and those that a decision of the API's design leaves out (ADR-0198). Measured against it, the part that stores files left four requirements unmet for the same reasons, two of which, 12.3.1 and 13.2.1, ADR-0198 leaves out for other components:

- the scanner speaks no TLS and asks for no credential, and the files bucket's key pair lasts until it is replaced;
- a client that can't send a credential with a request, such as an `<img>`, has only a URL to carry one (ADR-0113);
- a public file, an avatar or a workspace's picture is downloaded by its ID, which is its row's.

The alternatives were a link that an `<img>` couldn't use, and a second, random name for every public file.

## Decision

In the part that stores files, the bar leaves out four requirements, in three rows of the threat model's section "Relaxed requirements", each with its reason and the controls that stand in for it, as ADR-0198's are:

- 12.3.1 and 13.2.1, for the scanner, which the replicas reach in plain text and with no credential, on a network that only they and it join, and for the bucket's key pair, which lasts;
- 14.2.1, for a private file's signed URL, whose query holds its signature (PLATFORM-080);
- 11.5.1, for a public download's ID, a UUIDv7 with 62 random bits, where the requirement asks 128 of a value that admits to something.

## Consequences

- A fork without the part has none of these relaxations, and its map of the requirements holds no rows for them.
- An `<img>` shows a private file through its signed URL, which serves one file's download for an hour, and only while its session lasts and its user may still read the file.
- A public download's ID admits to that download alone, and whoever was given its link was meant to have the bytes.

## Status

Accepted.
