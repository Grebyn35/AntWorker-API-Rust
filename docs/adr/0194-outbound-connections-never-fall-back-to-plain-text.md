# ADR-0194: A deploy refuses a database or mail connection that could fall back to plain text

## Context

Requirements 12.3.1 and 12.3.2 of the Application Security Verification Standard (ASVS) ask that no connection fall back to plain text, and that a client check the server's certificate before it communicates. OPS-17 asks `sslmode=verify-full` of a managed database's URLs, and nothing required it: a URL without it lets the Postgres driver take TLS when the server offers it, and plain text otherwise, verifying nothing. Of two `sslmode` in one URL, the driver keeps the last. An email holds a code that proves an address or resets a password, and a mail server beyond the server could be reached without encryption.

The alternatives were:

- a check in the API alone, which can't tell a managed database from the bundled one, whose connection stays on the server;
- a check of the URL's text alone, which reads the first of two `sslmode` where the driver reads the last.

## Decision

- A deploy refuses a managed database's URL that doesn't set `sslmode=verify-full`, and email without encryption to a mail server that isn't at one of the server's own addresses (OPS-17).
- The API refuses a database's URL that names a query parameter twice, or has a fragment, so what the deploy's check reads of the URL is what the driver reads ([connections](../spec/platform.md#connections)).
- The setup of a server asks for the certificate of a managed database's own authority, which its URLs name as `sslrootcert`.

## Consequences

- Each connection to a managed database, and each to a mail server beyond the server, is encrypted, and a managed database's certificate is checked against its host's name.
- A provider whose authority is its own can be verified, once the operator gives its certificate at the setup.
- The API's refusal of a parameter named twice, or of a fragment, holds for the bundled database's URLs too, which the deploy's check of `sslmode` leaves alone.

## Status

Accepted.
