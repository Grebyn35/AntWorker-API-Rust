# ADR-0259: The untrusted client takes 6to4's relay range for a public one

## Context

The untrusted client fetches URLs that a third party gives, and its resolver keeps a name's public addresses alone (SEC-10). Of IPv6, it refuses `2002::/16`, the addresses of 6to4, which carries IPv6 over IPv4, whatever they carry, since each carries an IPv4 address that may be private. That raised whether `192.88.99.0/24` should go too: the anycast range of 6to4's relays, the hosts that pass its packets between IPv4 and IPv6, a range that many of them announce, so that a request reaches the nearest.

The alternative was to refuse that range as well. None of the categories of IPv4 addresses that the platform spec refuses names it, and a request to it reaches a relay on the internet, not a host behind the server.

## Decision

The untrusted client takes an address of `192.88.99.0/24` for a public one, while it refuses each of `2002::/16` (the platform spec's Design of outbound requests, SEC-10).

## Consequences

- The client fetches from an address of the range as from any public address, and only from the hosts that it is built with.
- The platform spec's categories stay the list that decides which IPv4 addresses are public.
- A host that serves only through a 6to4 address of `2002::/16` stays out of the client's reach, whatever IPv4 address the address carries.

## Status

Accepted.
