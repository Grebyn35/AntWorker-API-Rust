# ADR-0250: A closed set's value takes its one lower-case spelling

## Context

`platform::config` refuses at startup a value of a closed set that is none of its values, so a misconfiguration fails before the API serves (OPS-01). `ENVIRONMENT` and `LOG_LEVEL` were read in any case, so `ENVIRONMENT=Production` and `LOG_LEVEL=DEBUG` started the API, while other closed sets, such as `EMAIL`'s and `SMTP_SECURITY`'s, took one spelling, so `EMAIL=SMTP` failed startup. The settings read a closed set in two ways.

The alternative was to read every closed set in any case.

## Decision

A value of a closed set is written in its one spelling, in lower case, as `.env.example` gives it, and any other value is an error (OPS-01).

## Consequences

- Every closed set is read the same way, so a value has one spelling wherever settings hold it.
- A deployment whose settings spell `ENVIRONMENT` or `LOG_LEVEL` in another case fails startup until they are rewritten.
- OPS-01's tests refuse a value of each closed set that `serve` reads written in upper case.

## Status

Accepted.
