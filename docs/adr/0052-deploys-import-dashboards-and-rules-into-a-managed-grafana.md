# ADR-0052: A deploy imports the dashboards and alert rules into a managed Grafana

## Context

With a managed backend (ADR-0042), the dashboards and the alert rules stay the release's files (OBS-13, OBS-14), but a managed Grafana can't read provisioning files. Something has to put them there, keep the dashboards read-only, and evaluate the rules where their alerts reach someone.

Three alternatives lost:

- The rules in the stack's Mimir ruler. Grafana Cloud gives a new stack no Alertmanager that a ruler's alerts would reach, so they would notify no one.
- Routing by the release's `alertmanager.yaml`. Grafana imports an Alertmanager's configuration only through a preview that Grafana Cloud enables on request.
- An import that fails the deploy. A backend that is down mustn't keep a release from deploying.

## Decision

With Grafana Cloud, each deploy imports the release's dashboards and alert rules into the stack's Grafana, once the release's replicas serve (OBS-13, OBS-14; observability.md, "A managed backend"):

- The dashboards go into a folder that Viewers and Editors may only view, so only the import and the Grafana's administrators change them.
- The rules go in through Grafana's conversion of Prometheus rules, as rules that Grafana evaluates itself.
- Grafana's notification policies route the alerts, and every deploy warns until a policy reaches a contact point.
- A failed import only warns, and the Grafana keeps what it last imported.

## Consequences

- Whichever Grafana shows them, the files are the dashboards and the rules, and the checks read the files.
- The alert integrations of ADR-0049 serve the self-hosted stack: with a managed backend, the routing is set in Grafana, outside the release.
- The import signs in with a service account of the Admin role, since Grafana refuses an Editor both a folder's permissions and the conversion of rules.
- With a backend that has no Grafana, the backend's own tools hold the dashboards and the alerts, and every deploy warns that nothing imports them.

## Status

Accepted.
