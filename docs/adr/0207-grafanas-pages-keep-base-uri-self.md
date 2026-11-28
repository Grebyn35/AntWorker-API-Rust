# ADR-0207: Grafana's pages keep `base-uri 'self'`, leaving requirement 3.4.3 out

## Context

Requirement 3.4.3 of the Application Security Verification Standard (ASVS) asks a page's `Content-Security-Policy` for `base-uri 'none'`, with which a browser takes no base address from a page. The page of the Grafana that the deployment runs names a base address, `/`, to which the addresses of its scripts and styles are relative, so under `'none'` a page at a deeper path, such as a dashboard's, would load neither.

The alternatives were:

- a policy under which a dashboard's page loads neither its scripts nor its styles;
- a Grafana patched to name no base address;
- a deployment that serves no Grafana of its own.

## Decision

The security bar leaves out requirement 3.4.3 for Grafana's pages, recorded in the threat model's section "Relaxed requirements" as ADR-0198's relaxations are: their policy keeps `base-uri 'self'` where the requirement asks `'none'` (SEC-12).

## Consequences

- Grafana's pages load as its maker built them, under the pinned image.
- `'self'` keeps a page's base address at Grafana's own, so no markup that reached a page could turn its relative addresses to another host. The policy names scripts by a nonce, and holds `object-src 'none'` and `frame-ancestors 'none'` (SEC-12), and every viewer signs in (SEC-14).
- The API's own responses keep `base-uri 'none'`.

## Status

Accepted.
