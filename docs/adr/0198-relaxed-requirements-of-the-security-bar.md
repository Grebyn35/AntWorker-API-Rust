# ADR-0198: The security bar leaves out what one server and its tools can't meet

## Context

The security bar is Level 2 of the Application Security Verification Standard (ASVS), but for requirement 6.3.3 (ADR-0063). Measured against it, the API and its reference deployment left some requirements unmet for which no fix fits a deployment on one server, the tools it runs, or a decision of the API's design. Each such requirement needed a record of why it is left out, and of what stands in for it, as the threat model gives for 6.3.3.

The alternative was to meet each one: TLS and credentials between a dozen containers of one host, a secrets manager beside the secrets it would guard, another backup tool, codes that no authenticator app computes, a client's address in every log store, a list of the addresses beyond the server that their owners change, and a refusal of certificates that the public authorities issue.

## Decision

The bar leaves out, beside 6.3.3, the requirements that the reference deployment can't meet on one server or with the tools it runs, and those that a decision of the API's design leaves out. The threat model's section "Relaxed requirements" records each, with its reason and the controls that stand in for it, and the map of the requirements, `docs/operations/asvs.md`, marks each one's row "Relaxed". This decision leaves out:

- 12.3.1, 12.3.3 and 13.2.1, for the server's own services, which reach each other in plain text and, but for Postgres, with no credential, and for the server's packages, which may come over plain HTTP;
- 13.3.1, for the secrets, which are files, with no secrets manager;
- 11.3.1, 11.3.2, 11.3.3 and 11.4.1, for the encryption that pgBackRest does of the backups, and 11.2.2, for their passphrase and the bundled database's roles' passwords, which no task replaces;
- 11.4.1 and 6.5.5, for an authenticator app's codes, which a check accepts in the step after their own too;
- 6.3.2, for the bundled Postgres's superuser;
- 16.2.1, for a client's address, which no log line or span holds;
- 13.2.4, for the hosts beyond the server that the containers reach, which nothing confines;
- 11.2.3, for a server's certificate with a Rivest-Shamir-Adleman (RSA) key of 2,048 bits;
- 16.4.3, for the logs of the self-hosted stack, on the API's own server.

## Consequences

- The template states where it falls short of the bar, and what stands in for each shortfall, rather than claiming the bar whole.
- A fork whose product can't leave a requirement out builds what it asks, and takes it out of its row, as the threat model says.
- A change that adds a relaxation, or changes what stands in for one, changes the threat model's table and the map's rows in the same commit.

## Status

Accepted.
