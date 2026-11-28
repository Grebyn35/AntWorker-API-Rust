# ADR-0038: A verified database connection trusts the system's certificates

## Context

A database connection whose `sslmode` is `verify-ca` or `verify-full` checks the server's certificate against a set of certificate authorities, and something decides which. The driver offers two sources: the operating system's certificate store, whose files it reads each time it opens a verified connection, and a list compiled into the binary, `webpki-roots`.

The compiled-in list would avoid that read, a short blocking read on the async runtime, which CODE-05 allows only where the spec of the area names the call and when it runs. It lost on its license: `webpki-roots` is under CDLA-Permissive-2.0, which CODE-13 doesn't allow.

## Decision

A verified connection trusts the certificates in its URL's `sslrootcert`, if any, together with the system's: the operating system's certificate store, or instead the files that `SSL_CERT_FILE` and `SSL_CERT_DIR` name when either is set (platform spec, "Connections"). That spec names the read for CODE-05: it happens when the pool, or the readiness check, opens a connection, not on every query.

The API's other TLS clients, such as the mail transport and the telemetry exporters, verify their servers against the system's certificates, as a verified connection does (platform spec, "Sending email" and "Telemetry export").

## Consequences

- The image's base provides the operating system's certificate store (OPS-13).
- An operator chooses the certificates a container trusts through `SSL_CERT_FILE` and `SSL_CERT_DIR`, which the API leaves to the TLS library, and a private authority's certificate reaches a connection through `sslrootcert`, beside the system's.
- Opening a verified connection blocks the async runtime for the read of the certificates' files.

## Status

Accepted.
