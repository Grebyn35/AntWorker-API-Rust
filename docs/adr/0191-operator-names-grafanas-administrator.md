# ADR-0191: The operator names Grafana's administrator and chooses its password

## Context

Every Grafana starts with an administrator named `admin`. Requirement 6.3.2 of the Application Security Verification Standard (ASVS) asks that default accounts be absent or disabled, and requirement 6.4.1 that a generated first password never be the lasting one.

The alternative was a password that a deploy generates for the administrator, which its holder is asked to change. Nothing makes them do it, so the generated password would stay.

## Decision

Grafana's administrator signs in under a name and with a password that the operator chose at the setup of the server, in place of Grafana's own `admin`, and a deploy generates neither (SEC-14). A deploy refuses the name `admin`, and a password that is missing or shorter than 15 characters. Grafana creates its administrator with them the first time it starts, and reads them then alone, so the name and the password change in Grafana afterwards.

## Consequences

- The deployment holds no default account of Grafana's, and no generated password of its administrator's.
- The setup of a server with the self-hosted stack asks the operator for one more name and one more secret.
- Changing the administrator's name or password in the settings changes nothing in a Grafana that has started once.

## Status

Accepted.
