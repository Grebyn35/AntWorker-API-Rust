# ADR-0185: The deployment sets the components' security settings itself

## Context

The reference deployment runs components that the API doesn't build, such as Caddy, Grafana and Postgres, and many requirements of the security bar ask about what those components do: the versions and the cipher suites of a connection's TLS, a session's cookie and its lifetimes, a page's headers, the detail of an error in a log.

The alternative was to rest on the components' defaults. A default is stated nowhere in the deployment, and an update of a pinned image can move it unseen. One of them, the key under which Grafana hashes its sessions' tokens and encrypts what it stores, was the one that its image holds, a public value.

## Decision

The reference deployment's files set each setting of a component that a requirement of the security bar asks about, and the documents state the value of what a component gives no setting for. A requirement that a component has a setting for is met only when the deployment sets it, or a document states the value it keeps, as `docs/operations/asvs.md` says of a component's own code. Among those settings, each stated in its rule:

- the versions, the cipher suites and the certificates' key type of the proxy's TLS (OPS-17);
- Grafana's cookie, its sessions' lifetimes, its key and its headers (SEC-12, SEC-14);
- the bundled Postgres's log, which leaves out an error's detail (OBS-04).

## Consequences

- An update of a pinned image changes none of these settings by itself: a change to one is a change to the deployment's files.
- The deployment's files hold more settings than they would with the defaults, each one more to keep when a component renames or removes it.
- Where a component gives no setting, such as for the answer of Caddy's own server to a request that it refuses before a site handles it, the documents say what it does, and the map of the requirements counts it as the component's own code, which its maker answers for.

## Status

Accepted.
