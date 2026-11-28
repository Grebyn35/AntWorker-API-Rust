# ADR-0181: The collector's alert names the receiver or exporter that lost telemetry

## Context

The collector takes telemetry on more than one receiver, each with its own memory limit, and passes it on through more than one exporter, each to its own destination, such as a store of the stack or a managed backend. An alert that adds up every receiver's refusals and every exporter's failures fires the same whatever lost the data, and says neither whose telemetry was lost nor where it was going.
The receiver of the batches that the telemetry proxy forwards for users' clients has the lower memory limit, so its refusal of one client's flood would raise the same alert as a loss of the API's own telemetry. <!-- part: client_telemetry -->

The alternatives were one alert for the whole collector, which doesn't say whose telemetry it lost, and a rule that leaves some receivers out by their names, for a second alert to take, under which a rule of the core's would hold the names of the receivers that a part adds.

## Decision

`CollectorDroppingTelemetry` (OBS-14) raises an alert for each receiver that refused telemetry and for each exporter that failed to send it in the last 10 minutes, its `receiver` or its `exporter` label naming which, as the panels of the Telemetry pipeline dashboard name them. Traces that tail sampling dropped before deciding them raise one alert more, which names neither. The alert's runbook says what to do by the receiver or the exporter that it names.

## Consequences

- An alert says whose telemetry was lost or where it was going, so the operator starts from what it names, and two losses at once raise two alerts.
- The rule names no receiver and no exporter, so one that a fork adds is covered without a change to the rule, and the rule holds nothing of a part's.
- One fault, such as a store that is down, can raise an alert for each exporter that sends to it.

## Status

Accepted.
