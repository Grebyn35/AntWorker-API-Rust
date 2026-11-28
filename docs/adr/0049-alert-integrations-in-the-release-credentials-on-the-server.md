# ADR-0049: Alert integrations are the release's, their credentials the deployment's

## Context

With the self-hosted stack, Alertmanager routes each alert by its severity to a receiver, which notifies through its integrations, such as email or a chat webhook. In the template, the receivers notify no one. A deploy installs the release's files in the deployment's place, so an integration that an operator wrote into the server's copy of the file would last until the next deploy, and an integration's credential, such as a webhook's address, is a secret.

The alternatives were the whole configuration in the repository, where a secret can't go, and the whole configuration on the server, outside the release, unlike the alert rules, which are the release's files (OPS-14).

## Decision

The integrations are the release's: a fork adds them to the receivers `page` and `ticket` in `deploy/observability/alertmanager/alertmanager.yaml`, in its repository, so every deploy installs them. Their credentials are the deployment's: each comes from a file of the deployment's `secrets/alertmanager/`, which the deploy creates and keeps, through the integration's option for a file, such as `url_file` of `webhook_configs`, and `just server-setup` asks for each file that the integrations name (observability.md, "Alerts"; OPS-19).

## Consequences

- Every deploy installs the release's integrations as it installs its rules, and no credential is in the repository.
- Two deployments of one fork can notify different channels of the same kinds, through credentials of their own.
- A deploy with the self-hosted stack warns while no receiver names an integration.
- With a managed backend, Grafana's notification policies route the alerts instead (ADR-0052).

## Status

Accepted.
