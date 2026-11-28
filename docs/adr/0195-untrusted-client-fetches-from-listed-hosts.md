# ADR-0195: The untrusted client fetches only from the hosts it is built with

## Context

The untrusted client of `platform::outbound` fetches URLs that a third party gives. It checked the kind of an address, HTTPS and a public address after resolution, and each redirect alike, and took any public host, port and path, so a third party chose where the API's requests went. Requirements 1.3.6, 13.2.4 and 13.2.5 of the Application Security Verification Standard (ASVS) ask for a list of what such an address may reach.
The address of a user's picture that an OAuth provider gives is such a URL. <!-- part: files -->

The alternatives were:

- any public host, with the kind of its address alone checked, which leaves a third party to choose where the API's requests go;
- a list for each fetch, which a job would carry in its payload from the request that enqueued it, and which a job that an earlier release enqueued wouldn't hold;
- no redirect at all, which would refuse a host that answers with a redirect to another listed host.

## Decision

The untrusted client fetches only from the hosts that it is built with, each named as a URL holds it, over HTTPS at HTTPS's own port, and re-checks each redirect (SEC-10). Whoever builds the client names the hosts beforehand, in the code or in the deployment's settings.
The client that fetches a provider's picture is built with the hosts that the providers that are on name for their users' pictures (AUTH-097). <!-- part: files -->

## Consequences

- A URL that a third party gives reaches only a host that the code or the deployment named, and no host that a URL gives as an IP address.
- Each use of the client needs its list of hosts, and a host that a list leaves out is refused, so a third party that moves its content to a new host is refused there until the list names it.
- A list is a deployment's, not a request's, so a job that an earlier release enqueued is checked against the hosts of the release that runs it.

## Status

Accepted.
