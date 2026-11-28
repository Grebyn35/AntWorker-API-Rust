# ADR-0242: Outbound clients take no proxy from the environment

## Context

`platform::config` loads every setting, so what configures the API is what its settings say (OPS-01). The HTTP library of the API's clients, reqwest, reads `HTTP_PROXY`, `HTTPS_PROXY`, `ALL_PROXY` and `NO_PROXY` by default as it builds a client, and sends a request to the proxy that such a variable names, a request to a loopback address included. Only the untrusted client turned that off. So a variable that no setting names could send the other clients' requests through a proxy, which would also resolve their hosts in their place (SEC-10).

The alternative was the library's default, under which an operator's environment would send those requests through a proxy that no setting names.

## Decision

None of the API's outbound HTTP clients goes through a proxy, so none takes one from the environment (SEC-10). Each client that the API builds with reqwest calls its `no_proxy`, and the variables change nothing.

## Consequences

- Where the clients' requests go depends on the settings alone. A test holds each client to its server while `HTTP_PROXY` names a proxy (SEC-10's Check).
- A deployment whose network lets requests out only through a proxy gets none of the API's outbound requests out as the API is: its fork adds a setting for the proxy, and gives it to the clients (OPS-01, OPS-02).

## Status

Accepted.
