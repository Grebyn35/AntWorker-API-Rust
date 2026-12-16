# ADR-0283: A client's log attributes are kept under names of their own

## Context

Loki stores a log record that it takes over the OpenTelemetry Protocol (OTLP) as its line, its labels, and structured metadata. The structured metadata holds the record's attributes, its scope's, and those of its resource that aren't labels. Beside them it holds fields that Loki writes itself, from the record, such as `trace_id`, `span_id` and `severity_text`, and from its scope, such as `scope_name`. Loki names an attribute by writing each run of characters other than ASCII letters and digits as one `_`, and a map's values under the map's name and their key. Of a name that two of these take, a query reads one value. The pinned Loki, 3.7.10, showed both ways of losing a value:
- A record's attribute `trace_id` lost to the record's own trace ID.
- A scope's attribute `trace_id` took the record's own ID's place.

So did `trace.id`, `trace-id` and a map `trace` holding `id`. A name that this naming leaves empty, or `_` alone, refuses the whole push that holds it: an attribute named `""`, `...` or `__` answered 400, and the record beside it wasn't stored. The collector sends the batches of several users to Loki in one push, so one user's client could drop the lines of others. Both answered 200 to the clients.

The desktop client met the first case (#110). Its log line of a request names the trace of the API's answer as the attribute `trace_id`. For a request that carried no `traceparent`, which it sends before it knows that the person consents, that is not the record's own trace. Loki kept the record's ID alone, and an operator who started from the API's trace ID, which a person had copied, found the line in no query.

The alternatives were:

- **Each client names its attributes apart from Loki's fields,** as the desktop client could send `trace_id` under another name. It fixes one client, while any client of a deployment may send such a name. The name in Loki is still not the one in the device's log, which a person reads beside the ID they copied. And the nameless attribute's refusal stays.
- **The collector renames only the attributes whose name, as Loki writes it, is a field's.** Most names would stay as the client sent them. But the collector would hold a copy of Loki's naming, as regular expressions, and the list of the fields' names that the pinned Loki writes, which a later Loki can lengthen without a sign. It would reach a map's values only through the `flatten` function of the OpenTelemetry Transformation Language (OTTL), the collector's language for such changes, which also rewrites an array into a key for each item. And it leaves the nameless attribute's refusal.
- **The collector drops a scope's attributes,** as it does for a client's metrics, and renames the record's. A scope's attributes would no longer take a field's place, but a client's data would be lost where it is kept for a record's attributes.
- **Loki's own settings.** Its `otlp_config` can make an attribute a label, structured metadata, or nothing, but can't rename one. A managed backend's Loki isn't the deployment's to set either.

## Decision

The collector's pipeline of clients' log records writes `attribute.` before the name of each attribute of a record, and `scope.attribute.` before the name of each of its scope's (CLIENT_TELEMETRY-017). Loki keeps them as `attribute_` and `scope_attribute_` followed by the name as it writes it, such as `attribute_trace_id`. No field's name starts with either, and neither leaves a name empty. The pipeline is the same with a managed backend, whose exporters alone differ (CLIENT_TELEMETRY-016).

## Consequences

- A client's attribute keeps its value beside the record's own fields, and a record's own trace and span IDs are those that its record holds, whatever its attributes and its scope's are named.
- A client's record with an attribute whose name Loki can't write is kept, and so are the records that the collector sends with it.
- An operator queries a client's attribute `x.y` as `attribute_x_y`, where the API's own records keep their attributes' names. The template's dashboards read no attribute of a client's record. A line that names a trace in its attribute `trace_id` is found with `| trace_id="<trace ID>" or attribute_trace_id="<trace ID>"`, which observability.md gives under "Following a request from its trace ID".
- Two of a client's attributes that Loki names alike, such as `a.b` and `a_b`, still keep one value between them, which the client's choice of names settles.
- Loki reads an attribute named `level` of a record that holds no severity for the level that it detects of the line. A client's such attribute, now `attribute_level`, isn't read: a record of no severity with an attribute `level` of `error` was detected as `error` before, and as `unknown` now. A client that sends a record's level does so in the record's severity, which the protocol defines for it.
- A span's attributes keep their names: the clash is in Loki's naming of a log record.

## Status

Proposed.
