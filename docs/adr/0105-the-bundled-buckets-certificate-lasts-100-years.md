# ADR-0105: The bundled files bucket's certificate is issued once and lasts 100 years

## Context

The bundled files bucket of ADR-0098 serves HTTPS on the deployment's own network, with a certificate that an authority of the deployment's own signs, and the replicas and the copier trust that authority. A deploy issued a new certificate and a new authority once 30 days were left, and put the new authority in place while the bucket still served the old certificate: the copier, which reads the authority anew at each pass, failed until a deploy restarted the bucket, and running replicas trusted only the old authority.

The alternative was to issue the certificate and its authority anew before they expire, which gives the bucket a certificate that the replicas started before it don't trust.

## Decision

The bundled bucket's certificate and its authority are issued once, by the first deploy that runs the bucket, and last 100 years, so no deployment renews them.

## Consequences

- No deploy changes what the replicas and the copier trust, and no running replica loses its trust in the bucket.
- A shorter life gains nothing here: the authority's key is gone once it has signed, only the deployment's own network reaches the bucket, and none of the deployment's other secrets expire.

## Status

Superseded by ADR-0106.
