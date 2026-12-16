//! Clients' telemetry through the image and the observability stack that Compose runs
//! (CLIENT_TELEMETRY-011, CLIENT_TELEMETRY-012, CLIENT_TELEMETRY-014, CLIENT_TELEMETRY-015,
//! CLIENT_TELEMETRY-017 to CLIENT_TELEMETRY-021): what a consenting user's client sends the API
//! reaches Tempo, Loki and Prometheus through the collector's pipelines of clients' telemetry,
//! which keep the listed services' alone, of a span's or a log record's resource only what names
//! the client, its version and, on spans, its installation, a log record's attributes under names
//! that no field of the record, and no attribute of its resource, takes in Loki, of a log record
//! what Loki takes of it alone, at a time that Loki takes, in a push of its own, and of the metrics
//! what the configuration lists, added up over every installation. And through a deployment
//! whose telemetry goes to a managed backend (CLIENT_TELEMETRY-016). A body that isn't the
//! protocol's request, which the stack's collector refuses, answers 400
//! `client_telemetry.batch_refused` (CLIENT_TELEMETRY-009).

use std::{net::SocketAddr, path::Path, process::Output, time::Duration};

use serde_json::{Value, json};

use crate::{
    deployment::{Deployment, get_within, post_as, put_as},
    docker::{Container, lossy},
    image::PORT,
    support::{self, TestDatabase, http_exchange, users},
    traces::{fetch_once_it_holds, in_stack, serve_with_the_stack, why_nothing_arrived},
};

/// The service that the collector's configuration of clients' telemetry lists.
const CLIENT: &str = "com.antworker.client";

/// Sends `method` to `path` on `address`, with `headers` and the JSON `body`, and returns the
/// response's status and its body.
async fn send(
    address: SocketAddr,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &Value,
) -> (u16, String) {
    let body = body.to_string();
    let length = body.len().to_string();
    let mut headers = headers.to_vec();
    headers.extend([
        ("Content-Type", "application/json"),
        ("Content-Length", &length),
    ]);
    let response = http_exchange(address, method, path, &headers, &body)
        .await
        .expect("an answer");
    let status = response
        .split(' ')
        .nth(1)
        .and_then(|status| status.parse().ok())
        .expect("a status");
    let body = response.split("\r\n\r\n").nth(1).unwrap_or_default();
    (status, body.to_owned())
}

/// A replica of the image that forwards its clients' telemetry to the stack's collector, and the
/// `Authorization` of a user of its own who consents to their clients' telemetry.
async fn forwarding(database: &TestDatabase) -> (Container, String) {
    let server = serve_with_the_stack(
        database,
        &["CLIENT_TELEMETRY_ENDPOINT=http://collector:4319"],
    )
    .await;
    let bearer = consenting_user(server.address(PORT), "ada@example.com").await;
    (server, bearer)
}

/// The `Authorization` of a user whom `email` names, registered on the replica at `address`, who
/// consents to their clients' telemetry.
async fn consenting_user(address: SocketAddr, email: &str) -> String {
    let registration = users::registration(email);
    let (registered, session) = send(address, "POST", "/v1/users", &[], &registration).await;
    assert_eq!(registered, 201, "{session}");
    let session: Value = serde_json::from_str(&session).expect("a session");
    let bearer = format!(
        "Bearer {}",
        session["access_token"].as_str().expect("a token")
    );
    let (consented, body) = send(
        address,
        "PUT",
        "/v1/users/me/telemetry-consent",
        &[("Authorization", &bearer)],
        &json!({ "consented": true }),
    )
    .await;
    assert_eq!(consented, 200, "{body}");
    bearer
}

/// Sends `server` a batch of one log record of a trace of its own, with the `Authorization`
/// `bearer`, and waits until Loki holds it. The collector sends its pushes to Loki one at a time,
/// in the order that it took them (CLIENT_TELEMETRY-021), so it has then counted how each push of
/// a batch that `server` answered before this one ended.
async fn after_the_batch(server: &Container, bearer: &str) {
    let (trace, span) = ids();
    let batch = json!({ "resourceLogs": [{
        "resource": { "attributes": [attribute("service.name", CLIENT)] },
        "scopeLogs": [{ "logRecords": [{
            "body": { "stringValue": "a line after the batch" }, "traceId": trace, "spanId": span,
        }] }],
    }] });
    let sent = send(
        server.address(PORT),
        "POST",
        "/v1/users/me/telemetry/logs",
        &[("Authorization", bearer)],
        &batch,
    )
    .await;
    let after = fetch_once_it_holds(&lines_of(&trace, CLIENT), "a line after the batch");
    assert_eq!(sent, (200, "{}".to_owned()));
    assert!(
        after.status.success(),
        "{}\n{}",
        lossy(&after),
        why_nothing_arrived(server)
    );
}

/// What a shell of the stack printed: its standard output, without what Compose reports of the
/// container that it ran in, whose name holds the project's.
fn printed(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// A trace ID and a span ID that no other test's telemetry has.
#[expect(
    clippy::disallowed_methods,
    reason = "a trace's and a span's ID name no row (DATA-08)"
)]
fn ids() -> (String, String) {
    let trace = uuid::Uuid::new_v4().simple().to_string();
    let span = uuid::Uuid::new_v4().simple().to_string()[..16].to_owned();
    (trace, span)
}

/// The moment, by the tests' database, in nanoseconds since the epoch, as the protocol's JSON
/// holds a time.
async fn now(database: &TestDatabase) -> String {
    database
        .owner_reads("SELECT (extract(epoch FROM now()) * 1000000000)::bigint::text")
        .await
        .remove(0)
}

/// An attribute whose value is a string, as the protocol's JSON holds one.
fn attribute(key: &str, value: &str) -> Value {
    json!({ "key": key, "value": { "stringValue": value } })
}

/// The resource that a client's SDK sends: `service`, if any, the client's version and its
/// installation, and the name of its user's machine.
fn resource(service: Option<&str>) -> Value {
    let mut attributes = vec![
        attribute("service.version", "1.2.3"),
        attribute("service.instance.id", "installation-42"),
        attribute("host.name", "adas-laptop"),
    ];
    attributes.extend(service.map(|service| attribute("service.name", service)));
    json!({ "attributes": attributes })
}

/// A resource that names its service twice, as `first` and then as `second`, which the protocol
/// forbids and the collector's receiver takes.
fn named_twice(first: &str, second: &str) -> Value {
    json!({ "attributes": [
        attribute("service.name", first),
        attribute("service.name", second),
        attribute("service.version", "1.2.3"),
    ] })
}

/// A batch of one span of `trace`, named `name`, from `service`.
fn spans(service: Option<&str>, trace: &str, span: &str, name: &str, at: &str) -> Value {
    spans_of(&resource(service), trace, span, name, at)
}

/// A batch of one span of `trace`, named `name`, of `resource`.
fn spans_of(resource: &Value, trace: &str, span: &str, name: &str, at: &str) -> Value {
    json!({ "resourceSpans": [{
        "resource": resource,
        "scopeSpans": [{ "scope": { "name": "client" }, "spans": [{
            "traceId": trace, "spanId": span, "name": name, "kind": 1,
            "startTimeUnixNano": at, "endTimeUnixNano": at,
        }] }],
    }] })
}

/// A batch of one log record of `trace`, whose line is `line`, from `service`.
fn records(service: Option<&str>, trace: &str, span: &str, line: &str, at: &str) -> Value {
    records_of(&resource(service), trace, span, line, at)
}

/// A batch of one log record of `trace`, whose line is `line`, of `resource`.
fn records_of(resource: &Value, trace: &str, span: &str, line: &str, at: &str) -> Value {
    json!({ "resourceLogs": [{
        "resource": resource,
        "scopeLogs": [{ "scope": { "name": "client" }, "logRecords": [{
            "timeUnixNano": at, "severityNumber": 9, "severityText": "INFO",
            "body": { "stringValue": line }, "traceId": trace, "spanId": span,
        }] }],
    }] })
}

/// The address of Loki's query for the lines of `trace` from services that match `services`.
fn lines_of(trace: &str, services: &str) -> String {
    format!(
        "http://loki:3100/loki/api/v1/query_range?query=%7Bservice_name%3D~%22{services}%22%7D%20%7C%20trace_id%3D%22{trace}%22"
    )
}

#[tokio::test]
async fn client_telemetry_011_a_client_s_spans_and_log_records_reach_tempo_and_loki() {
    let database = TestDatabase::empty().await;
    let (server, bearer) = forwarding(&database).await;
    let (address, authorization) = (server.address(PORT), [("Authorization", bearer.as_str())]);
    let (trace, span) = ids();
    let at = now(&database).await;

    let sent_spans = send(
        address,
        "POST",
        "/v1/users/me/telemetry/traces",
        &authorization,
        &spans(Some(CLIENT), &trace, &span, "settings opened", &at),
    )
    .await;
    let sent_records = send(
        address,
        "POST",
        "/v1/users/me/telemetry/logs",
        &authorization,
        &records(Some(CLIENT), &trace, &span, "the settings opened", &at),
    )
    .await;
    // A request of the client's own trace, which ends in an error, so the collector keeps the
    // API's spans of it (OBS-08).
    let parent = format!("00-{trace}-{span}-01");
    let failed = send(
        address,
        "GET",
        "/v1/no-such-resource",
        &[("traceparent", &parent)],
        &json!({}),
    )
    .await;
    // The client's span and the API's reach Tempo through pipelines of their own, so the test
    // waits for each: the trace that holds the API's span then still holds the client's.
    let stored_trace = format!("http://tempo:3200/api/traces/{trace}");
    let clients = fetch_once_it_holds(&stored_trace, "installation-42");
    let stored = fetch_once_it_holds(&stored_trace, support::service_name());
    let lines = fetch_once_it_holds(&lines_of(&trace, CLIENT), "the settings opened");

    assert_eq!(sent_spans, (200, "{}".to_owned()));
    assert_eq!(sent_records, (200, "{}".to_owned()));
    assert_eq!(failed.0, 404, "{}", failed.1);
    assert!(
        clients.status.success() && stored.status.success() && lines.status.success(),
        "{}\n{}\n{}\n{}",
        lossy(&clients),
        lossy(&stored),
        lossy(&lines),
        why_nothing_arrived(&server)
    );
    // The trace holds the client's span beside the API's, under what names the client alone.
    let (stored, lines) = (lossy(&stored), lossy(&lines));
    for kept in [CLIENT, "settings opened", "1.2.3", "installation-42"] {
        assert!(stored.contains(kept), "no {kept} in {stored}");
    }
    assert!(!stored.contains("adas-laptop"), "{stored}");
    // The log record keeps the client's name and version, and no installation.
    assert!(lines.contains("1.2.3"), "{lines}");
    for dropped in ["installation-42", "adas-laptop"] {
        assert!(!lines.contains(dropped), "{dropped} in {lines}");
    }
}

#[tokio::test]
async fn client_telemetry_012_the_collector_stores_nothing_of_a_service_it_doesn_t_list() {
    let database = TestDatabase::empty().await;
    let (server, bearer) = forwarding(&database).await;
    let (address, authorization) = (server.address(PORT), [("Authorization", bearer.as_str())]);
    let (trace, span) = ids();
    let at = now(&database).await;
    let api = support::service_name();

    // The telemetry of a service that the collector doesn't list, the API's own name among them,
    // and of one without a name, then that of a listed one, which the pipelines pass last.
    for (service, line) in [
        (Some(api), "a line that passes for the API's"),
        (
            Some("another-client"),
            "a line of a client that isn't listed",
        ),
        (None, "a line of no service"),
        (Some(CLIENT), "a line of a listed client"),
    ] {
        let (traces, logs) = (
            spans(service, &trace, &span, line, &at),
            records(service, &trace, &span, line, &at),
        );
        let sent = send(
            address,
            "POST",
            "/v1/users/me/telemetry/traces",
            &authorization,
            &traces,
        )
        .await;
        assert_eq!(sent, (200, "{}".to_owned()), "{service:?}");
        let sent = send(
            address,
            "POST",
            "/v1/users/me/telemetry/logs",
            &authorization,
            &logs,
        )
        .await;
        assert_eq!(sent, (200, "{}".to_owned()), "{service:?}");
    }
    let stored = fetch_once_it_holds(
        &format!("http://tempo:3200/api/traces/{trace}"),
        "a line of a listed client",
    );
    let lines = fetch_once_it_holds(&lines_of(&trace, ".%2B"), "a line of a listed client");

    assert!(
        stored.status.success() && lines.status.success(),
        "{}\n{}\n{}",
        lossy(&stored),
        lossy(&lines),
        why_nothing_arrived(&server)
    );
    for kept in [lossy(&stored), lossy(&lines)] {
        for dropped in [
            "a line that passes for the API's",
            "a line of a client that isn't listed",
            "a line of no service",
            "another-client",
        ] {
            assert!(!kept.contains(dropped), "{dropped} in {kept}");
        }
    }
}

#[tokio::test]
async fn client_telemetry_012_a_resource_that_names_its_service_twice_is_stored_under_the_first_name_alone()
 {
    let database = TestDatabase::empty().await;
    let (server, bearer) = forwarding(&database).await;
    let (address, authorization) = (server.address(PORT), [("Authorization", bearer.as_str())]);
    let (trace, span) = ids();
    let at = now(&database).await;
    let api = support::service_name();

    // A resource whose first name isn't listed, and whose second is, then one whose first name
    // is listed, and whose second is the API's own, which the pipelines pass last.
    for (resource, line) in [
        (named_twice(api, CLIENT), "a line under a first name"),
        (named_twice(CLIENT, api), "a line under a second name"),
    ] {
        let sent = send(
            address,
            "POST",
            "/v1/users/me/telemetry/traces",
            &authorization,
            &spans_of(&resource, &trace, &span, line, &at),
        )
        .await;
        assert_eq!(sent, (200, "{}".to_owned()), "{line}");
        let sent = send(
            address,
            "POST",
            "/v1/users/me/telemetry/logs",
            &authorization,
            &records_of(&resource, &trace, &span, line, &at),
        )
        .await;
        assert_eq!(sent, (200, "{}".to_owned()), "{line}");
    }
    // The line is the listed client's, and no other service's.
    let stored = fetch_once_it_holds(
        &format!("http://tempo:3200/api/traces/{trace}"),
        "a line under a second name",
    );
    let clients = fetch_once_it_holds(&lines_of(&trace, CLIENT), "a line under a second name");
    let lines = fetch_once_it_holds(&lines_of(&trace, ".%2B"), "a line under a second name");

    assert!(
        stored.status.success() && clients.status.success() && lines.status.success(),
        "{}\n{}\n{}\n{}",
        lossy(&stored),
        lossy(&clients),
        lossy(&lines),
        why_nothing_arrived(&server)
    );
    for kept in [printed(&stored), printed(&lines)] {
        assert!(kept.contains(CLIENT), "{kept}");
        for dropped in ["a line under a first name", api] {
            assert!(!kept.contains(dropped), "{dropped} in {kept}");
        }
    }
}

/// What Loki's answer `answer` to a query holds of the line `line`: its labels and its structured
/// metadata, which Loki answers together, as the stream of the line, or null, without the line.
fn stored_with(answer: &str, line: &str) -> Value {
    let streams: Value = serde_json::from_str(answer).expect("Loki's answer");
    streams["data"]["result"]
        .as_array()
        .expect("a result")
        .iter()
        .find(|stream| {
            stream["values"]
                .as_array()
                .is_some_and(|values| values.iter().any(|value| value[1] == line))
        })
        .map(|stream| stream["stream"].clone())
        .unwrap_or_default()
}

/// The batch that `client_telemetry_017_` sends, at `at`, of three records, each of the trace and
/// the span `own`:
/// - the first record's attributes take the names of fields that Loki writes of the record, and
///   of the attributes of its resource that it keeps, and name the trace and the span `named`;
/// - the second record has one attribute, whose name is empty, which Loki can't write;
/// - the third record has none.
fn clashing_batch(at: &str, own: (&str, &str), named: (&str, &str)) -> Value {
    let record = |line: &str, attributes: Vec<Value>| {
        json!({
            "timeUnixNano": at, "severityNumber": 9, "severityText": "INFO",
            "body": { "stringValue": line }, "traceId": own.0, "spanId": own.1,
            "attributes": attributes,
        })
    };
    json!({ "resourceLogs": [{
        "resource": resource(Some(CLIENT)),
        "scopeLogs": [{
            "logRecords": [
                record("a line that names another trace", vec![
                    attribute("trace_id", named.0),
                    attribute("span_id", named.1),
                    attribute("severity_text", "another severity"),
                    attribute("service.name", "another service"),
                    attribute("service.version", "another version"),
                ]),
                record("a line with a nameless attribute", vec![attribute("", "nameless")]),
                record("a line of no attribute", Vec::new()),
            ],
        }],
    }] })
}

#[tokio::test]
async fn client_telemetry_017_a_record_s_attributes_are_kept_beside_its_own_fields() {
    let database = TestDatabase::empty().await;
    let (server, bearer) = forwarding(&database).await;
    let (address, authorization) = (server.address(PORT), [("Authorization", bearer.as_str())]);
    let (trace, span) = ids();
    // Another trace and span, which a record's attributes name, as a client's line names the
    // trace of an answer.
    let (named_trace, named_span) = ids();
    let at = now(&database).await;
    let batch = clashing_batch(&at, (&trace, &span), (&named_trace, &named_span));

    let sent = send(
        address,
        "POST",
        "/v1/users/me/telemetry/logs",
        &authorization,
        &batch,
    )
    .await;
    // The query finds the lines by the trace that each record holds.
    let lines = fetch_once_it_holds(&lines_of(&trace, CLIENT), "a line of no attribute");

    assert_eq!(sent, (200, "{}".to_owned()));
    assert!(
        lines.status.success(),
        "{}\n{}",
        lossy(&lines),
        why_nothing_arrived(&server)
    );
    let lines = printed(&lines);
    let named = stored_with(&lines, "a line that names another trace");
    assert!(!named.is_null(), "{lines}");
    for (name, value) in [
        ("trace_id", trace.as_str()),
        ("span_id", span.as_str()),
        ("severity_text", "INFO"),
        ("service_name", CLIENT),
        ("service_version", "1.2.3"),
        ("attribute_trace_id", named_trace.as_str()),
        ("attribute_span_id", named_span.as_str()),
        ("attribute_severity_text", "another severity"),
        ("attribute_service_name", "another service"),
        ("attribute_service_version", "another version"),
    ] {
        assert_eq!(named[name], value, "{name} in {named}");
    }
    // The record whose attribute Loki couldn't name is kept, and keeps neither other record of its
    // batch from Loki.
    let nameless = stored_with(&lines, "a line with a nameless attribute");
    assert!(!nameless.is_null(), "{lines}");
    assert_eq!(nameless["attribute_"], "nameless", "{nameless}");
    assert_eq!(nameless["trace_id"], trace.as_str(), "{nameless}");
    assert!(
        !stored_with(&lines, "a line of no attribute").is_null(),
        "{lines}"
    );
}

/// How many of the clients' log records the collector counts as failed to send to Loki: the sum
/// of `otelcol_exporter_send_failed_log_records_total` of `otlp_http/loki_clients`, which the
/// collector creates at its first failure, so that one that never failed counts none.
fn failed_to_loki() -> f64 {
    let metrics = in_stack("wget -qO- http://collector:8888/metrics");
    assert!(metrics.status.success(), "{}", lossy(&metrics));
    printed(&metrics)
        .lines()
        .filter(|line| {
            line.starts_with("otelcol_exporter_send_failed_log_records_total{")
                && line.contains(r#"exporter="otlp_http/loki_clients""#)
        })
        .map(|line| {
            line.rsplit(' ')
                .next()
                .and_then(|count| count.parse::<f64>().ok())
                .expect("a count")
        })
        .sum()
}

/// Sends the batch of log records `batch` to `server` with the `Authorization` `bearer`, then a
/// batch after it, as [`after_the_batch`] does, and once Loki holds the line `last` of `trace`,
/// which the batch holds, returns what Loki holds of the trace, from `from` to `to`, in
/// nanoseconds since the epoch: every record of the batch that Loki keeps, since the collector
/// sends a batch to Loki as a push of its own.
async fn stored_of(
    (server, bearer): (&Container, &str),
    batch: &Value,
    (trace, last): (&str, &str),
    (from, to): (i128, i128),
) -> String {
    let sent = send(
        server.address(PORT),
        "POST",
        "/v1/users/me/telemetry/logs",
        &[("Authorization", bearer)],
        batch,
    )
    .await;
    assert_eq!(sent, (200, "{}".to_owned()));
    after_the_batch(server, bearer).await;
    let lines = fetch_once_it_holds(
        &format!(
            "{}&start={from}&end={to}&limit=1000",
            lines_of(trace, CLIENT)
        ),
        last,
    );
    assert!(
        lines.status.success(),
        "{}\n{}",
        lossy(&lines),
        why_nothing_arrived(server)
    );
    printed(&lines)
}

/// The lines that Loki's answer `answer` to a query holds, of every stream, with the moment of
/// each, in nanoseconds since the epoch.
fn lines_in(answer: &str) -> Vec<(i128, String)> {
    let streams: Value = serde_json::from_str(answer).expect("Loki's answer");
    streams["data"]["result"]
        .as_array()
        .expect("a result")
        .iter()
        .flat_map(|stream| stream["values"].as_array().expect("values").clone())
        .map(|value| {
            (
                value[0]
                    .as_str()
                    .and_then(|at| at.parse().ok())
                    .expect("a moment"),
                value[1].as_str().expect("a line").to_owned(),
            )
        })
        .collect()
}

/// A moment in nanoseconds since the epoch, as `now` and Loki write it.
fn nanoseconds(at: &str) -> i128 {
    at.parse().expect("a moment")
}

/// A record of `trace` and `span`, at `at`, whose line is `line`, with `attributes`.
fn line_of(at: &str, (trace, span): (&str, &str), line: &str, attributes: Vec<Value>) -> Value {
    json!({
        "timeUnixNano": at, "body": { "stringValue": line }, "traceId": trace, "spanId": span,
        "attributes": attributes,
    })
}

/// A batch of `records` of one resource, which names `CLIENT` and holds `versions`, of one scope.
fn logs_of(versions: Vec<Value>, scope: &Value, records: Vec<Value>) -> Value {
    let mut attributes = vec![attribute("service.name", CLIENT)];
    attributes.extend(versions);
    json!({ "resourceLogs": [{
        "resource": { "attributes": attributes },
        "scopeLogs": [{ "scope": scope, "logRecords": records }],
    }] })
}

/// The batch that `client_telemetry_018_` sends of each version, at `at`, of the trace and the span
/// `own`: a resource of each, with a scope, a record whose line names the version, and one of
/// neither a body nor an attribute.
fn versioned_batch(at: &str, own: (&str, &str)) -> Value {
    // A version of 32 bytes, which the collector keeps whole, one of 33, of which it keeps 32, one
    // of 20 characters of 3 bytes each, of which it keeps the 10 within its first 32 bytes, one
    // that is a number, and a version named twice, of which it reads the first.
    let mut resources = Vec::new();
    for (versions, line) in [
        (
            vec![attribute("service.version", &"v".repeat(32))],
            "a line of a version of 32 bytes",
        ),
        (
            vec![attribute("service.version", &"w".repeat(33))],
            "a line of a version of 33 bytes",
        ),
        (
            vec![attribute("service.version", &"€".repeat(20))],
            "a line of a long version",
        ),
        (
            vec![json!({ "key": "service.version", "value": { "intValue": "7" } })],
            "a line of a version that is a number",
        ),
        (
            vec![
                attribute("service.version", "1.0.0"),
                attribute("service.version", "2.0.0"),
            ],
            "a line of two versions",
        ),
    ] {
        let scope = json!({
            "name": "a logger", "version": "4.5.6", "droppedAttributesCount": 3,
            "attributes": [attribute("module", "settings")],
        });
        let mut records = vec![line_of(at, own, line, Vec::new())];
        // A record of neither a body nor an attribute, which the collector drops.
        records.push(
            json!({ "timeUnixNano": at, "traceId": own.0, "spanId": own.1, "severityNumber": 9 }),
        );
        resources.push(logs_of(versions, &scope, records)["resourceLogs"][0].clone());
    }
    json!({ "resourceLogs": resources })
}

#[tokio::test]
async fn client_telemetry_018_a_log_record_keeps_nothing_of_its_scope_and_32_bytes_of_its_version()
{
    let database = TestDatabase::empty().await;
    let (server, bearer) = forwarding(&database).await;
    let (trace, span) = ids();
    let at = now(&database).await;
    let window = (
        nanoseconds(&at) - 60_000_000_000,
        nanoseconds(&at) + 60_000_000_000,
    );
    let batch = versioned_batch(&at, (&trace, &span));

    let failed = failed_to_loki();
    let lines = stored_of(
        (&server, &bearer),
        &batch,
        (&trace, "a line of two versions"),
        window,
    )
    .await;

    // The trace holds the five lines alone: no record of neither a body nor an attribute.
    let mut held: Vec<String> = lines_in(&lines).into_iter().map(|(_, line)| line).collect();
    held.sort();
    assert_eq!(
        held,
        [
            "a line of a long version",
            "a line of a version of 32 bytes",
            "a line of a version of 33 bytes",
            "a line of a version that is a number",
            "a line of two versions"
        ],
        "{lines}"
    );
    for (line, version) in [
        ("a line of a version of 32 bytes", Some("v".repeat(32))),
        ("a line of a version of 33 bytes", Some("w".repeat(32))),
        ("a line of a long version", Some("€".repeat(10))),
        ("a line of a version that is a number", None),
        ("a line of two versions", Some("1.0.0".to_owned())),
    ] {
        let stored = stored_with(&lines, line);
        assert_eq!(stored["service_name"], CLIENT, "{stored}");
        assert_eq!(
            stored.get("service_version").cloned(),
            version.map(Value::from),
            "{stored}"
        );
        // Nothing of the scope.
        let names = stored.as_object().expect("a record's fields");
        for (name, value) in names {
            assert!(
                !name.starts_with("scope") && !name.contains("module") && value != "a logger",
                "{name} in {stored}"
            );
        }
    }
    assert_eq!(failed_to_loki(), failed);
}

/// The attributes of the record of shaped attributes that `client_telemetry_018_` sends: a map,
/// an array, a name given twice, and names of 64 characters and longer, with `attribute.`.
fn shaped_attributes() -> Vec<Value> {
    let nested = |key: &str, values: Vec<Value>| json!({ "key": key, "value": { "kvlistValue": { "values": values } } });
    vec![
        nested(
            "map",
            vec![
                attribute("b", "a map's value"),
                nested(
                    "c",
                    vec![json!({ "key": "d", "value": { "boolValue": true } })],
                ),
            ],
        ),
        json!({ "key": "list", "value": { "arrayValue": { "values": [
            { "stringValue": "first" }, { "stringValue": "second" },
        ] } } }),
        attribute("twice", "the first value"),
        attribute("twice", "the last value"),
        // With `attribute.`, a name of 64 characters, two longer, and one that only its
        // map's name makes longer, once flattened.
        attribute(&"n".repeat(54), "a name of 64 characters"),
        attribute(&"m".repeat(55), "a name of 65 characters"),
        attribute(&"o".repeat(60), "a name of 70 characters"),
        // A name of 64 characters that takes 118 bytes, which the bound, of characters, keeps.
        attribute(&"é".repeat(54), "a name of 64 characters in 118 bytes"),
        nested(
            "p",
            vec![attribute(&"q".repeat(60), "a name of 72 characters")],
        ),
    ]
}

/// The records of a string of each length that `client_telemetry_018_` sends, at `at`, of the
/// trace and the span `own`.
fn strings_of_each_length(at: &str, own: (&str, &str)) -> Vec<Value> {
    vec![
        // Strings of 32,768 bytes, which the collector keeps whole, and of 32,769.
        line_of(
            at,
            own,
            "a line of a string of 32,768 bytes",
            vec![attribute("s", &"x".repeat(32_768))],
        ),
        line_of(
            at,
            own,
            "a line of a string of 32,769 bytes",
            vec![attribute("s", &"y".repeat(32_769))],
        ),
        // A string that the collector cuts to 32,768 bytes before it measures them.
        line_of(
            at,
            own,
            "a line of a long string",
            vec![attribute("long", &"x".repeat(70_000))],
        ),
        line_of(
            at,
            own,
            "a line of a long string of wide characters",
            vec![attribute("wide", &"€".repeat(11_000))],
        ),
    ]
}

/// The records that `client_telemetry_018_` sends of each shape of attributes, at `at`, of the
/// trace and the span `own`, the last of which is `the last line`.
fn attributes_of_each_shape(at: &str, own: (&str, &str)) -> Vec<Value> {
    let many = |count: usize| {
        (0..count)
            .map(|index| attribute(&format!("k{index}"), "v"))
            .collect::<Vec<_>>()
    };
    let mut records = vec![line_of(
        at,
        own,
        "a line of shaped attributes",
        shaped_attributes(),
    )];
    records.extend(strings_of_each_length(at, own));
    records.extend([
        // 100 attributes, which it keeps, 101, and 130, past the 128 entries that Loki takes of a
        // record, and one array of 101 items, which it counts once flattened.
        line_of(at, own, "a line of 100 attributes", many(100)),
        // 100 attributes beside one whose name is longer than 64 characters, which it drops
        // before it counts them.
        line_of(at, own, "a line of 100 attributes and a long name", {
            let mut attributes = many(100);
            attributes.push(attribute(&"l".repeat(60), "a name of 70 characters"));
            attributes
        }),
        line_of(at, own, "a line of 101 attributes", many(101)),
        line_of(at, own, "a line of 130 attributes", many(130)),
        line_of(
            at,
            own,
            "a line of an array of 101 items",
            vec![json!({ "key": "items", "value": { "arrayValue": {
                "values": vec![json!({ "stringValue": "an item" }); 101],
            } } })],
        ),
        // Attributes that take 61,440 bytes as `name=value` pairs, `attribute.a=`, 32,768 bytes,
        // a space, `attribute.b=` and 28,647 bytes, which it keeps, a byte more, and ones past the
        // 65,536 bytes that Loki takes of a record.
        line_of(
            at,
            own,
            "a line of 61,440 bytes of attributes",
            vec![
                attribute("a", &"x".repeat(32_768)),
                attribute("b", &"y".repeat(28_647)),
            ],
        ),
        // Those 61,440 bytes beside an attribute whose name is longer than 64 characters, which it
        // drops before it measures them.
        line_of(
            at,
            own,
            "a line of 61,440 bytes of attributes and a long name",
            vec![
                attribute("a", &"x".repeat(32_768)),
                attribute("b", &"y".repeat(28_647)),
                attribute(&"l".repeat(60), &"z".repeat(1_000)),
            ],
        ),
        line_of(
            at,
            own,
            "a line of 61,441 bytes of attributes",
            vec![
                attribute("a", &"x".repeat(32_768)),
                attribute("b", &"y".repeat(28_648)),
            ],
        ),
        line_of(
            at,
            own,
            "a line of 66,000 bytes of attributes",
            vec![
                attribute("a", &"x".repeat(32_000)),
                attribute("b", &"y".repeat(32_000)),
                attribute("c", &"z".repeat(2_000)),
            ],
        ),
        // A record of an attribute and no body, which it keeps, as an empty line.
        json!({
            "timeUnixNano": at, "traceId": own.0, "spanId": own.1,
            "attributes": [attribute("only", "an attribute")],
        }),
        line_of(at, own, "the last line", Vec::new()),
    ]);
    records
}

/// Asserts what Loki's answer `lines` holds of the records of [`strings_of_each_length`], and of
/// the name of 64 characters in 118 bytes of `shaped`, the record of shaped attributes.
fn strings_were_cut(lines: &str, shaped: &Value) {
    for (line, kept) in [
        ("a line of a string of 32,768 bytes", "x".repeat(32_768)),
        ("a line of a string of 32,769 bytes", "y".repeat(32_768)),
    ] {
        assert_eq!(stored_with(lines, line)["attribute_s"], kept, "{line}");
    }
    // Loki writes the run of `.` and `é` as one `_`.
    assert_eq!(
        shaped["attribute_"], "a name of 64 characters in 118 bytes",
        "{shaped}"
    );
    let long = stored_with(lines, "a line of a long string");
    assert_eq!(long["attribute_long"], "x".repeat(32_768));
    // 10,922 characters of 3 bytes are the most that 32,768 bytes hold.
    let wide = stored_with(lines, "a line of a long string of wide characters");
    assert_eq!(wide["attribute_wide"], "€".repeat(10_922));
}

#[tokio::test]
async fn client_telemetry_018_a_log_record_keeps_its_attributes_flattened_within_loki_s_limits() {
    let database = TestDatabase::empty().await;
    let (server, bearer) = forwarding(&database).await;
    let (trace, span) = ids();
    let at = now(&database).await;
    let window = (
        nanoseconds(&at) - 60_000_000_000,
        nanoseconds(&at) + 60_000_000_000,
    );
    let records = attributes_of_each_shape(&at, (&trace, &span));
    let batch = logs_of(
        vec![attribute("service.version", "1.2.3")],
        &json!({}),
        records,
    );

    let failed = failed_to_loki();
    let lines = stored_of(
        (&server, &bearer),
        &batch,
        (&trace, "the last line"),
        window,
    )
    .await;

    let shaped = stored_with(&lines, "a line of shaped attributes");
    for (name, value) in [
        ("attribute_map_b", "a map's value"),
        ("attribute_map_c_d", "true"),
        ("attribute_list_0", "first"),
        ("attribute_list_1", "second"),
        ("attribute_twice", "the last value"),
    ] {
        assert_eq!(shaped[name], value, "{name} in {shaped}");
    }
    assert_eq!(
        shaped[format!("attribute_{}", "n".repeat(54))],
        "a name of 64 characters",
        "{shaped}"
    );
    for dropped in [
        format!("attribute_{}", "m".repeat(55)),
        format!("attribute_{}", "o".repeat(60)),
        format!("attribute_p_{}", "q".repeat(60)),
    ] {
        assert!(shaped.get(&dropped).is_none(), "{dropped} in {shaped}");
    }
    strings_were_cut(&lines, &shaped);
    let attributes_of = |line: &str| {
        let stored = stored_with(&lines, line);
        assert!(!stored.is_null(), "no {line} in {lines}");
        stored
            .as_object()
            .expect("a record's fields")
            .keys()
            .filter(|name| name.starts_with("attribute_"))
            .count()
    };
    for (line, kept) in [
        ("a line of 100 attributes", 100),
        ("a line of 100 attributes and a long name", 100),
        ("a line of 101 attributes", 0),
        ("a line of 130 attributes", 0),
        ("a line of an array of 101 items", 0),
        ("a line of 61,440 bytes of attributes", 2),
        ("a line of 61,440 bytes of attributes and a long name", 2),
        ("a line of 61,441 bytes of attributes", 0),
        ("a line of 66,000 bytes of attributes", 0),
    ] {
        assert_eq!(attributes_of(line), kept, "{line}");
    }
    // The record of an attribute and no body, kept as an empty line.
    assert_eq!(
        stored_with(&lines, "")["attribute_only"],
        "an attribute",
        "{lines}"
    );
    // A record that Loki would have refused alone failed no push.
    assert_eq!(failed_to_loki(), failed);
}

/// The records that `client_telemetry_019_` sends of each shape of a body and a severity, at
/// `at`, of the trace and the span `own`, the last of which is `the last line`.
fn bodies_of_each_shape(at: &str, own: (&str, &str)) -> Vec<Value> {
    let record = |body: Value, severity: &str| {
        json!({
            "timeUnixNano": at, "body": body, "severityText": severity, "traceId": own.0,
            "spanId": own.1,
        })
    };
    vec![
        record(
            json!({ "kvlistValue": { "values": [
                attribute("b", "2"),
                { "key": "a", "value": { "arrayValue": { "values": [
                    { "intValue": "1" }, { "boolValue": true },
                ] } } },
            ] } }),
            "INFO",
        ),
        record(json!({ "bytesValue": "AQID" }), "INFO"),
        // A map that holds a double that is NaN, which `String` can't write.
        record(
            json!({ "kvlistValue": { "values": [
                { "key": "nan", "value": { "doubleValue": "NaN" } },
            ] } }),
            "a severity of a body that is NaN",
        ),
        // A map whose JSON passes 262,144 bytes, which the collector cuts once it is a string.
        record(
            json!({ "kvlistValue": { "values": [attribute("a", &"x".repeat(300_000))] } }),
            "INFO",
        ),
        // Severities of 64 bytes, which it keeps whole, of 65, and of 30 characters of 3 bytes
        // each.
        record(
            json!({ "stringValue": "a line of a severity of 64 bytes" }),
            &"S".repeat(64),
        ),
        record(
            json!({ "stringValue": "a line of a severity of 65 bytes" }),
            &"T".repeat(65),
        ),
        record(
            json!({ "stringValue": "a line of a long severity" }),
            &"€".repeat(30),
        ),
        record(json!({ "stringValue": "the last line" }), "INFO"),
    ]
}

#[tokio::test]
async fn client_telemetry_019_a_log_record_s_body_and_severity_become_a_line_that_loki_takes() {
    let database = TestDatabase::empty().await;
    let (server, bearer) = forwarding(&database).await;
    let (trace, span) = ids();
    let at = now(&database).await;
    let window = (
        nanoseconds(&at) - 60_000_000_000,
        nanoseconds(&at) + 60_000_000_000,
    );
    let records = bodies_of_each_shape(&at, (&trace, &span));
    let batch = logs_of(
        vec![attribute("service.version", "1.2.3")],
        &json!({}),
        records,
    );

    let failed = failed_to_loki();
    let lines = stored_of(
        (&server, &bearer),
        &batch,
        (&trace, "the last line"),
        window,
    )
    .await;

    let held: Vec<String> = lines_in(&lines).into_iter().map(|(_, line)| line).collect();
    for line in [
        r#"{"a":[1,true],"b":"2"}"#.to_owned(),
        "010203".to_owned(),
        String::new(),
        // The map's JSON, `{"a":"` and as many `x` as make 262,144 bytes.
        format!(r#"{{"a":"{}"#, "x".repeat(262_138)),
    ] {
        assert!(
            held.contains(&line),
            "no line of {} bytes among lines of {:?} bytes",
            line.len(),
            held.iter().map(String::len).collect::<Vec<_>>()
        );
    }
    assert_eq!(
        stored_with(&lines, "")["severity_text"],
        "a severity of a body that is NaN"
    );
    // 21 characters of 3 bytes are the most that 64 bytes hold.
    for (line, severity) in [
        ("a line of a severity of 64 bytes", "S".repeat(64)),
        ("a line of a severity of 65 bytes", "T".repeat(64)),
        ("a line of a long severity", "€".repeat(21)),
    ] {
        assert_eq!(
            stored_with(&lines, line)["severity_text"],
            severity,
            "{line}"
        );
    }
    assert_eq!(failed_to_loki(), failed);
}

#[tokio::test]
async fn client_telemetry_019_a_line_past_262_144_bytes_is_cut_at_a_character_s_end() {
    let database = TestDatabase::empty().await;
    let (server, bearer) = forwarding(&database).await;
    let (trace, span) = ids();
    let at = now(&database).await;
    let window = (
        nanoseconds(&at) - 60_000_000_000,
        nanoseconds(&at) + 60_000_000_000,
    );
    let line = |text: String| line_of(&at, (&trace, &span), &text, Vec::new());
    // A line of 262,144 bytes, which the collector keeps whole, one of 262,145, and one of 87,382
    // characters of 3 bytes each, 262,146 bytes, past the 262,144 that Loki takes.
    let batch = logs_of(
        vec![attribute("service.version", "1.2.3")],
        &json!({}),
        vec![
            line("K".repeat(262_144)),
            line("L".repeat(262_145)),
            line("€".repeat(87_382)),
            line("the last line".to_owned()),
        ],
    );

    let failed = failed_to_loki();
    let lines = stored_of(
        (&server, &bearer),
        &batch,
        (&trace, "the last line"),
        window,
    )
    .await;

    let held: Vec<String> = lines_in(&lines).into_iter().map(|(_, line)| line).collect();
    // 87,381 characters of 3 bytes are the most that 262,144 bytes hold.
    for line in ["K".repeat(262_144), "L".repeat(262_144), "€".repeat(87_381)] {
        assert!(
            held.contains(&line),
            "no line of {} bytes among lines of {:?} bytes",
            line.len(),
            held.iter().map(String::len).collect::<Vec<_>>()
        );
    }
    assert_eq!(failed_to_loki(), failed);
}

/// The records that `client_telemetry_020_` sends, of the trace and the span `own`, each at the
/// seconds from `at`, in nanoseconds since the epoch, that its line names, or at the times that it
/// names. The record of now comes first, so that those behind it are more than an hour behind the
/// newest that their stream holds, and the last is `the last line`. A window's edge is tried 10
/// seconds on each side, the nearest that a test comes to the collector's clock.
fn timed_records(at: i128, own: (&str, &str)) -> Vec<Value> {
    let seconds = |count: i128| (at + count * 1_000_000_000).to_string();
    let timed = |offset: i128, line: &str| line_of(&seconds(offset), own, line, Vec::new());
    let line = |text: &str| json!({ "stringValue": text });
    let observed = |offset: i128, text: &str| {
        json!({
            "observedTimeUnixNano": seconds(offset), "traceId": own.0, "spanId": own.1,
            "body": line(text),
        })
    };
    vec![
        timed(0, "a line of now"),
        timed(-7_200, "a line of two hours ago"),
        timed(-1_810, "a line of 30 minutes and 10 seconds ago"),
        timed(-1_790, "a line of 29 minutes and 50 seconds ago"),
        timed(290, "a line of 4 minutes and 50 seconds ahead"),
        timed(310, "a line of 5 minutes and 10 seconds ahead"),
        timed(900, "a line of 15 minutes ahead"),
        observed(-7_200, "a line of an observed time alone, two hours ago"),
        observed(-1_810, "a line observed 30 minutes and 10 seconds ago"),
        observed(-1_790, "a line observed 29 minutes and 50 seconds ago"),
        observed(-600, "a line of an observed time alone, 10 minutes ago"),
        observed(290, "a line observed 4 minutes and 50 seconds ahead"),
        observed(310, "a line observed 5 minutes and 10 seconds ahead"),
        json!({
            "timeUnixNano": seconds(0), "observedTimeUnixNano": seconds(-7_200),
            "traceId": own.0, "spanId": own.1,
            "body": line("a line of now, observed two hours ago"),
        }),
        // Its time and its observed time both outside the window: it keeps the first.
        json!({
            "timeUnixNano": seconds(-7_200), "observedTimeUnixNano": seconds(900),
            "traceId": own.0, "spanId": own.1,
            "body": line("a line of two hours ago, observed 15 minutes ahead"),
        }),
        json!({ "traceId": own.0, "spanId": own.1, "body": line("a line of no time") }),
        timed(0, "the last line"),
    ]
}

/// The lines of [`timed_records`] that keep their time, or whose observed time Loki takes, each
/// with the seconds from the moment of the test that its time, or its observed time, is.
const KEPT_THEIR_TIME: [(i128, &str); 7] = [
    (0, "a line of now"),
    (-1_790, "a line of 29 minutes and 50 seconds ago"),
    (290, "a line of 4 minutes and 50 seconds ahead"),
    (-600, "a line of an observed time alone, 10 minutes ago"),
    (-1_790, "a line observed 29 minutes and 50 seconds ago"),
    (290, "a line observed 4 minutes and 50 seconds ahead"),
    (0, "a line of now, observed two hours ago"),
];

/// The lines of [`timed_records`] that take the moment that the collector takes them, each with
/// the seconds from the moment of the test of the time that its `client_time` keeps.
const TOOK_THE_MOMENT: [(i128, &str); 8] = [
    (-7_200, "a line of two hours ago"),
    (-1_810, "a line of 30 minutes and 10 seconds ago"),
    (310, "a line of 5 minutes and 10 seconds ahead"),
    (900, "a line of 15 minutes ahead"),
    (-7_200, "a line of an observed time alone, two hours ago"),
    (-1_810, "a line observed 30 minutes and 10 seconds ago"),
    (310, "a line observed 5 minutes and 10 seconds ahead"),
    (-7_200, "a line of two hours ago, observed 15 minutes ahead"),
];

#[tokio::test]
async fn client_telemetry_020_a_log_record_outside_loki_s_window_takes_the_moment_it_arrives() {
    let database = TestDatabase::empty().await;
    let (server, bearer) = forwarding(&database).await;
    let (trace, span) = ids();
    let at = nanoseconds(&now(&database).await);
    let seconds = |count: i128| at + count * 1_000_000_000;
    let batch = logs_of(
        vec![attribute("service.version", "1.2.3")],
        &json!({}),
        timed_records(at, (&trace, &span)),
    );

    let failed = failed_to_loki();
    let lines = stored_of(
        (&server, &bearer),
        &batch,
        (&trace, "the last line"),
        (seconds(-9_000), seconds(1_800)),
    )
    .await;
    let after = nanoseconds(&now(&database).await);

    let held = lines_in(&lines);
    let moment_of = |line: &str| {
        let found = held
            .iter()
            .find(|(_, held)| held == line)
            .map(|(at, _)| *at);
        assert!(found.is_some(), "no {line} in {lines}");
        found.expect("a line of the batch")
    };
    // Those within the window keep their time, or Loki takes their observed time, and no
    // client_time.
    for (offset, line) in KEPT_THEIR_TIME {
        assert_eq!(moment_of(line), seconds(offset), "{line}");
        assert!(
            stored_with(&lines, line).get("client_time").is_none(),
            "{line}"
        );
    }
    // Those outside it take the moment that the collector took them, and keep their own time.
    for (offset, line) in TOOK_THE_MOMENT {
        let moment = moment_of(line);
        assert!(
            at <= moment && moment <= after,
            "{line} at {moment}, sent from {at} to {after}"
        );
        assert_eq!(
            stored_with(&lines, line)["client_time"],
            seconds(offset).to_string(),
            "{line}"
        );
    }
    // A record of neither time takes the moment too.
    let stamped = moment_of("a line of no time");
    assert!(at <= stamped && stamped <= after, "{stamped}");
    assert!(
        stored_with(&lines, "a line of no time")
            .get("client_time")
            .is_none()
    );
    assert_eq!(failed_to_loki(), failed);
}

/// `text` with each byte but an ASCII letter or digit written as `%` and its two hexadecimal
/// digits, as a URL's query holds it.
fn percent_encoded(text: &str) -> String {
    text.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

/// Appends `value` to `bytes` as the protocol's binary encoding writes a number: in groups of 7
/// bits, the lowest first, each but the last with its highest bit set.
fn varint(mut value: usize, bytes: &mut Vec<u8>) {
    while value >= 0x80 {
        bytes.push(u8::try_from(value % 0x80).expect("7 bits") | 0x80);
        value /= 0x80;
    }
    bytes.push(u8::try_from(value).expect("7 bits"));
}

/// The field `number` of the protocol's binary encoding, which holds `content`.
fn field(number: u8, content: &[u8]) -> Vec<u8> {
    let mut bytes = vec![(number << 3) | 2];
    varint(content.len(), &mut bytes);
    bytes.extend_from_slice(content);
    bytes
}

/// A batch of log records, in the protocol's binary encoding, of a resource that names `CLIENT`
/// and `version`, which holds as many as 1,048,576 bytes hold of the smallest records that the
/// collector keeps, and how many: each holds one attribute, of no name and no value, which takes 4
/// bytes of the batch.
fn smallest_records(version: &str) -> (Vec<u8>, usize) {
    // A string attribute: its key, field 1, and its value, field 2, whose string is field 1.
    let named = |key: &str, value: &str| {
        field(
            1,
            &[
                field(1, key.as_bytes()),
                field(2, &field(1, value.as_bytes())),
            ]
            .concat(),
        )
    };
    // The resource, field 1 of a resource's logs, holds its attributes in field 1.
    let resource = field(
        1,
        &[
            named("service.name", CLIENT),
            named("service.version", version),
        ]
        .concat(),
    );
    // A record holds an attribute in field 6, and a scope's logs a record in field 2.
    let record = field(2, &field(6, &[]));
    let mut count = (1_048_576 - resource.len()) / record.len();
    let batch = |count: usize| {
        let scope = field(2, &record.repeat(count));
        field(1, &[resource.clone(), scope].concat())
    };
    while batch(count).len() > 1_048_576 {
        count -= 1;
    }
    (batch(count), count)
}

#[tokio::test]
async fn client_telemetry_021_a_batch_of_the_most_records_that_repeat_the_most_reaches_loki_whole()
{
    let database = TestDatabase::empty().await;
    let (server, bearer) = forwarding(&database).await;
    // A version of the 32 bytes that the collector keeps, of this test alone.
    let (version, _) = ids();
    let (batch, count) = smallest_records(&version);
    let length = batch.len().to_string();

    // The batch takes the user's budget of a minute, so the batch after it is another user's.
    let another = consenting_user(server.address(PORT), "grace@example.com").await;

    let failed = failed_to_loki();
    let response = http_exchange(
        server.address(PORT),
        "POST",
        "/v1/users/me/telemetry/logs",
        &[
            ("Authorization", bearer.as_str()),
            ("Content-Type", "application/x-protobuf"),
            ("Content-Length", &length),
        ],
        &batch,
    )
    .await
    .expect("an answer");
    // The collector gives each record the moment that it takes it, as it holds neither time.
    let query = format!(
        "sum(count_over_time({{service_name=\"{CLIENT}\"}} | service_version=\"{version}\" [10m]))"
    );
    let counted = fetch_once_it_holds(
        &format!(
            "http://loki:3100/loki/api/v1/query?query={}",
            percent_encoded(&query)
        ),
        &format!("\"{count}\""),
    );

    after_the_batch(&server, &another).await;

    assert!(response.starts_with("HTTP/1.1 200 "), "{response}");
    assert!(
        counted.status.success(),
        "{}\n{}",
        lossy(&counted),
        why_nothing_arrived(&server)
    );
    assert_eq!(failed_to_loki(), failed);
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "a test may block (CODE-05), and reads the collector's configuration"
)]
fn client_telemetry_021_the_collector_sends_each_batch_of_log_records_alone_one_push_at_a_time() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../deploy/observability/collector/clients.yaml");
    let clients: Value = serde_saphyr::from_str(
        &std::fs::read_to_string(&path).expect("the configuration of clients' telemetry"),
    )
    .expect("YAML");
    let pipeline = &clients["service"]["pipelines"]["logs/clients"];
    // No batch processor joins batches: such a processor's name is `batch`, or starts with
    // `batch/`.
    let processors = pipeline["processors"].as_array().expect("processors");
    assert!(
        processors.iter().all(|name| {
            let name = name.as_str().expect("a processor's name");
            name != "batch" && !name.starts_with("batch/")
        }),
        "{processors:?}"
    );
    // Nor does its exporter, which sends one push at a time.
    for exporter in pipeline["exporters"].as_array().expect("exporters") {
        let queue =
            &clients["exporters"][exporter.as_str().expect("an exporter's name")]["sending_queue"];
        assert_ne!(queue["enabled"], false, "{exporter}");
        assert_eq!(queue["num_consumers"], 1, "{exporter}");
        assert!(queue.get("batch").is_none(), "{exporter}");
    }
}

/// Where the stack's collector serves the series that it adds up from the clients' metrics.
const SERVED: &str = "http://collector:9464/metrics";

/// The buckets' boundaries that the collector's configuration lists for the template's metric.
const BOUNDS: [f64; 14] = [
    0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1.0, 2.5, 5.0, 7.5, 10.0,
];

/// The series that counts the template's metric's requests, as the collector serves it: of the
/// points that kept `status`, or else `error`, or neither.
fn series(status: Option<u16>, error: Option<&str>) -> String {
    let mut labels = String::new();
    if let Some(error) = error {
        labels.push_str(&format!("error_type=\"{error}\","));
    }
    if let Some(status) = status {
        labels.push_str(&format!("http_response_status_code=\"{status}\","));
    }
    format!("http_client_request_duration_seconds_count{{{labels}job=\"{CLIENT}\"}}")
}

/// What the collector serves of `series` in `served`, if it serves it.
fn value_of(served: &str, series: &str) -> Option<f64> {
    served.lines().find_map(|line| {
        line.strip_prefix(series)?
            .strip_prefix(' ')?
            .trim()
            .parse()
            .ok()
    })
}

/// Everything that the collector serves now.
fn served() -> String {
    let output = in_stack(&format!("wget -qO- '{SERVED}'"));
    assert!(output.status.success(), "{}", lossy(&output));
    printed(&output)
}

/// Waits until the collector serves `series`, with `value` if one is given, and returns what it
/// then serves, of every series. The wait runs in a shell of the stack, as
/// [`fetch_once_it_holds`]'s does.
fn once_served(server: &Container, series: &str, value: Option<f64>) -> String {
    let (flags, wanted) = match value {
        Some(value) => ("-qxF", format!("{series} {value}")),
        None => ("-qF", format!("{series} ")),
    };
    let output = in_stack(&format!(
        "timeout 60 sh -c 'until wget -qO /tmp/served \"$0\" && grep {flags} \"$1\" /tmp/served; do sleep 1; done' \
         '{SERVED}' '{wanted}' && cat /tmp/served"
    ));
    assert!(
        output.status.success(),
        "no {wanted}\n{}\n{}",
        lossy(&output),
        why_nothing_arrived(server)
    );
    printed(&output)
}

/// A point of a histogram that counts `count` requests in its first bucket, with `attributes`.
fn point(attributes: &Value, count: u64, at: &str) -> Value {
    let mut buckets = vec!["0".to_owned(); BOUNDS.len() + 1];
    buckets[0] = count.to_string();
    json!({
        "attributes": attributes, "startTimeUnixNano": at, "timeUnixNano": at,
        "count": count.to_string(), "sum": 0.001, "bucketCounts": buckets,
        "explicitBounds": BOUNDS,
    })
}

/// The template's metric as the collector's configuration lists it, holding `points`: a
/// histogram in seconds, of what the client measured since its last points.
fn listed(points: &[Value]) -> Value {
    json!({
        "name": "http.client.request.duration", "unit": "s",
        "histogram": { "aggregationTemporality": 1, "dataPoints": points },
    })
}

/// One resource's part of a batch of metrics: `metric`, from `resource`, measured by a library
/// that names itself.
fn measured(resource: &Value, metric: &Value) -> Value {
    json!({
        "resource": resource,
        "scopeMetrics": [{
            "scope": { "name": "a-client-library", "version": "9.9.9" },
            "metrics": [metric],
        }],
    })
}

/// The attribute that holds a response's status, as the conventions do: an integer.
fn status(code: u16) -> Value {
    json!({ "key": "http.response.status_code", "value": { "intValue": code.to_string() } })
}

/// Sends `parts`, each one resource's metrics, as one batch to `address`, and asserts that the
/// API took it.
async fn send_metrics(address: SocketAddr, bearer: &str, parts: &[Value]) {
    let sent = send(
        address,
        "POST",
        "/v1/users/me/telemetry/metrics",
        &[("Authorization", bearer)],
        &json!({ "resourceMetrics": parts }),
    )
    .await;
    assert_eq!(sent, (200, "{}".to_owned()));
}

/// Sends one point of `count` requests with `attributes`, from the listed client, and waits until
/// the collector has added it to `series`: to what it served of the series before, or, while it
/// served none, to whatever it still held of it. Returns what the collector then serves of every
/// series. No other test sends points of `series`.
async fn add(
    server: &Container,
    bearer: &str,
    series: &str,
    attributes: &Value,
    count: u64,
    at: &str,
) -> String {
    let before = value_of(&served(), series);
    let part = measured(
        &resource(Some(CLIENT)),
        &listed(&[point(attributes, count, at)]),
    );
    send_metrics(server.address(PORT), bearer, &[part]).await;
    #[expect(clippy::cast_precision_loss, reason = "a test's few requests")]
    let wanted = before.map(|before| before + count as f64);
    once_served(server, series, wanted)
}

#[tokio::test]
async fn client_telemetry_014_a_client_s_metrics_reach_prometheus_added_up_over_its_installations()
{
    let database = TestDatabase::empty().await;
    let (server, bearer) = forwarding(&database).await;
    let at = now(&database).await;
    let ok = series(Some(200), None);
    // What an SDK's instrumentation of HTTP requests sends with a point, beside its status.
    let attributes = json!([
        status(200),
        attribute("http.request.method", "GET"),
        attribute("server.address", "api.example.com"),
        attribute(
            "url.full",
            "https://api.example.com/v1/users/me?token=secret"
        ),
    ]);

    // Three requests that one installation measured, then five of another's.
    let first = add(&server, &bearer, &ok, &attributes, 3, &at).await;
    let first = value_of(&first, &ok).expect("the series");
    let mut other = resource(Some(CLIENT));
    other["attributes"][1] = attribute("service.instance.id", "installation-7");
    let part = measured(&other, &listed(&[point(&attributes, 5, &at)]));
    send_metrics(server.address(PORT), &bearer, &[part]).await;
    let both = once_served(&server, &ok, Some(first + 5.0));
    // Prometheus scrapes the series every 15 seconds.
    let query = "http://prometheus:9090/api/v1/query?query=http_client_request_duration_seconds_count%7Bhttp_response_status_code%3D%22200%22%7D";
    let scraped = in_stack(&format!(
        "timeout 60 sh -c 'until wget -qO /tmp/scraped \"$0\" && grep -qF \"$1\" /tmp/scraped; do sleep 1; done' \
         '{query}' ',\"{}\"]}}' && cat /tmp/scraped",
        first + 5.0
    ));

    assert!(first >= 3.0, "{first}");
    assert!(
        scraped.status.success(),
        "{}\n{}",
        lossy(&scraped),
        why_nothing_arrived(&server)
    );
    // One series, under the client's name, with the status as its one attribute: nothing of the
    // client's version, its installations, its user's machine, its library, or of what else a
    // point held.
    let scraped: Value = serde_json::from_str(&printed(&scraped)).expect("Prometheus's answer");
    let result = scraped["data"]["result"].as_array().expect("the series");
    assert_eq!(result.len(), 1, "{result:?}");
    let labels = result[0]["metric"].as_object().expect("its labels");
    let mut names: Vec<&str> = labels.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        ["__name__", "http_response_status_code", "instance", "job"]
    );
    assert_eq!(labels["job"], CLIENT);
    assert_eq!(labels["instance"], "collector:9464");
    for dropped in [
        "1.2.3",
        "installation",
        "adas-laptop",
        "a-client-library",
        "GET",
        "secret",
    ] {
        assert!(!both.contains(dropped), "{dropped} in {both}");
    }
}

/// The statuses whose series the test of what the collector keeps reads: 404, under which it
/// keeps points, 500, which one of those points names second, and nine that the points it drops
/// name.
const READ: [u16; 11] = [404, 500, 501, 502, 503, 504, 505, 511, 417, 421, 428];

/// The attribute that says why a request failed, as the conventions name it.
fn error(kind: &str) -> Value {
    attribute("error.type", kind)
}

/// A histogram named `name`, in `unit`, of one point, whose temporality the protocol numbers
/// `temporality`: 1 for a point that holds what the client measured since its last one.
fn named(name: &str, unit: &str, temporality: u8, point: &Value) -> Value {
    json!({
        "name": name, "unit": unit,
        "histogram": { "aggregationTemporality": temporality, "dataPoints": [point] },
    })
}

/// One point in each series that the test of what the collector keeps reads, so that the
/// collector serves them all before the test's other points come: one for each status of
/// [`READ`], one for each kind of failure that the series tell apart, and one that names neither.
fn one_in_each(at: &str) -> Value {
    let mut points: Vec<Value> = READ
        .iter()
        .map(|code| point(&json!([status(*code)]), 1, at))
        .collect();
    for kind in ["timeout", "connection_error", "a kind that isn't listed"] {
        points.push(point(&json!([error(kind)]), 1, at));
    }
    points.push(point(&json!([]), 1, at));
    measured(&resource(Some(CLIENT)), &listed(&points))
}

/// The points that the collector keeps, each in the series that the test expects it in. Under
/// 404: one that names its status beside attributes that the configuration doesn't list, one that
/// names two statuses, one of a resource that names two services, `api` second, and one whose sum
/// is 0 and one whose sum is a billion, the bounds of the sums it keeps. Without a status: one
/// whose status isn't of the lists, and one whose status isn't an integer. By why the request
/// failed: a listed kind, one that isn't listed, and a point that names two kinds.
fn kept(at: &str, api: &str) -> Vec<Value> {
    let client = resource(Some(CLIENT));
    let one = |attributes: Value, count: u64| point(&attributes, count, at);
    let mut least = one(json!([status(404)]), 1_000);
    least["sum"] = json!(0.0);
    let mut most = one(json!([status(404)]), 10_000);
    most["sum"] = json!(1.0e9);
    vec![
        measured(
            &client,
            &listed(&[
                one(
                    json!([
                        status(404),
                        error("404"),
                        attribute("url.path", "/v1/users/7")
                    ]),
                    1,
                ),
                one(json!([status(404), status(500)]), 10),
                least,
                most,
            ]),
        ),
        measured(
            &named_twice(CLIENT, api),
            &listed(&[one(json!([status(404)]), 100)]),
        ),
        measured(
            &client,
            &listed(&[
                one(json!([status(299)]), 1),
                one(json!([attribute("http.response.status_code", "200")]), 10),
            ]),
        ),
        measured(
            &client,
            &listed(&[
                one(json!([error("timeout")]), 1),
                one(json!([error("java.net.UnknownHostException")]), 1),
                one(json!([error("connection_error"), error("timeout")]), 1),
            ]),
        ),
    ]
}

/// The points that the collector drops, each of which names a status of [`READ`] that no kept
/// point names: another metric; the listed one whose points hold what the client measured since
/// it started, in milliseconds, in other buckets, with a sum that is no number, that is just
/// below 0 or that is just above a billion, and with the flag of a point that holds no value; and
/// the listed one from a client that isn't listed, and from a resource whose first name, `api`,
/// isn't listed.
fn dropped(at: &str, api: &str) -> Vec<Value> {
    let client = resource(Some(CLIENT));
    let one = |code: u16| point(&json!([status(code)]), 1, at);
    let mut other_buckets = one(504);
    other_buckets["explicitBounds"] = json!([0.1, 1.0, 10.0]);
    other_buckets["bucketCounts"] = json!(["1", "0", "0", "0"]);
    let mut no_number = one(505);
    no_number["sum"] = json!("NaN");
    let mut no_value = one(511);
    no_value["flags"] = json!(1);
    let mut below = one(417);
    below["sum"] = json!(-0.001);
    let mut above = one(421);
    above["sum"] = json!(1.0e9 + 0.001);
    let metric = "http.client.request.duration";
    vec![
        measured(&client, &named("another.metric", "s", 1, &one(501))),
        measured(&client, &named(metric, "s", 2, &one(502))),
        measured(&client, &named(metric, "ms", 1, &one(503))),
        measured(
            &client,
            &listed(&[other_buckets, no_number, no_value, below, above]),
        ),
        measured(&resource(Some("another-client")), &listed(&[one(428)])),
        measured(&named_twice(api, CLIENT), &listed(&[one(428)])),
    ]
}

/// By how much `series` grew from what the collector served `before` to what it served `after`.
fn grew(before: &str, after: &str, series: &str) -> f64 {
    let value = |served: &str| value_of(served, series).expect("the collector serves the series");
    value(after) - value(before)
}

#[tokio::test]
async fn client_telemetry_015_the_collector_keeps_of_a_client_s_metrics_what_its_configuration_lists()
 {
    let database = TestDatabase::empty().await;
    let (server, bearer) = forwarding(&database).await;
    let address = server.address(PORT);
    let at = now(&database).await;
    let api = support::service_name();
    let mut read: Vec<String> = READ.iter().map(|code| series(Some(*code), None)).collect();
    for kind in ["timeout", "connection_error", "_OTHER"] {
        read.push(series(None, Some(kind)));
    }
    read.push(series(None, None));
    // A point of a series of its own, that of the status 426, ends each step: the pipeline
    // passes the batches on in the order they came, so once the collector has added that point,
    // it has taken what the test sent before it.
    let (last, its_status) = (series(Some(426), None), json!([status(426)]));

    send_metrics(address, &bearer, &[one_in_each(&at)]).await;
    let before = add(&server, &bearer, &last, &its_status, 1, &at).await;
    let mut parts = kept(&at, api);
    parts.extend(dropped(&at, api));
    send_metrics(address, &bearer, &parts).await;
    let after = add(&server, &bearer, &last, &its_status, 1, &at).await;

    let grown: Vec<f64> = read
        .iter()
        .map(|series| grew(&before, &after, series))
        .collect();
    // 404 by its five kept points' 1, 10, 100, 1,000 and 10,000 requests, 500 by none, though a
    // kept point names it second, and none of the nine statuses that the dropped points name;
    // then each kind of failure by one point; then the series of neither by its two points' 1 and
    // 10 requests.
    assert_eq!(
        grown,
        [
            11_111.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 11.0
        ],
        "{read:?}\n{after}"
    );
    // Each series that the collector serves is under the listed client's name, by a status, by a
    // kind of failure, or by neither.
    for line in after.lines().filter(|line| !line.starts_with('#')) {
        let labels = line
            .split_once('{')
            .and_then(|(_, rest)| rest.rsplit_once('}'))
            .map_or("", |(labels, _)| labels);
        let mut names: Vec<&str> = labels
            .split(',')
            .filter_map(|label| label.split_once('='))
            .map(|(name, _)| name)
            .filter(|name| *name != "le")
            .collect();
        names.sort_unstable();
        assert!(
            matches!(
                names.as_slice(),
                ["job"] | ["http_response_status_code", "job"] | ["error_type", "job"]
            ),
            "{line}"
        );
        assert!(line.contains(&format!("job=\"{CLIENT}\"")), "{line}");
        assert!(
            line.starts_with("http_client_request_duration_seconds_"),
            "{line}"
        );
    }
}

#[tokio::test]
async fn client_telemetry_009_the_stack_s_collector_refuses_a_body_that_isn_t_the_protocol_s_request()
 {
    let database = TestDatabase::empty().await;
    let (server, bearer) = forwarding(&database).await;
    let (address, authorization) = (server.address(PORT), [("Authorization", bearer.as_str())]);

    let (refused, problem) = send(
        address,
        "POST",
        "/v1/users/me/telemetry/traces",
        &authorization,
        &json!({ "resourceSpans": 5 }),
    )
    .await;

    assert_eq!(refused, 400, "{problem}\n{}", server.logs());
    let problem: Value = serde_json::from_str(&problem).expect("a problem");
    assert_eq!(problem["code"], "client_telemetry.batch_refused");
}

/// Registers a user on `deployment`, has them consent to their clients' telemetry, and returns
/// their access token.
fn consenting(deployment: &Deployment) -> String {
    let token = deployment.registered("ada@example.com");
    let consented = put_as(
        deployment.server.caddy_root(),
        deployment.url("https", 443, "/v1/users/me/telemetry-consent"),
        token.clone(),
        json!({ "consented": true }).to_string(),
    );
    assert_eq!(consented, 200);
    token
}

#[tokio::test]
async fn client_telemetry_016_a_deployment_sends_its_managed_backend_its_clients_telemetry() {
    let deployment = Deployment::with_a_managed_backend().await;
    let token = consenting(&deployment);
    let root = deployment.server.caddy_root();
    let url = |path: &str| deployment.url("https", 443, path);
    let (trace, span) = ids();
    let at = deployment.sql("SELECT (extract(epoch FROM now()) * 1000000000)::bigint::text");
    let at = at.trim();
    let points = listed(&[point(&json!([status(200)]), 3, at)]);
    let metrics = json!({ "resourceMetrics": [measured(&resource(Some(CLIENT)), &points)] });

    let (features, _, capabilities) = get_within(
        root.clone(),
        url("/v1/capabilities"),
        Duration::from_secs(10),
    );
    let sent = [
        (
            "/v1/users/me/telemetry/traces",
            spans(Some(CLIENT), &trace, &span, "settings opened", at),
        ),
        (
            "/v1/users/me/telemetry/logs",
            records(Some(CLIENT), &trace, &span, "the settings opened", at),
        ),
        ("/v1/users/me/telemetry/metrics", metrics),
    ]
    .map(|(path, batch)| {
        post_as(
            root.clone(),
            url(path),
            Some(token.clone()),
            batch.to_string(),
        )
    });
    // The collector scrapes the series that it adds up every 15 seconds.
    let received = deployment.server.shell(&format!(
        "timeout 120 sh -c 'until grep resourceSpans /root/backend/out/telemetry.json 2> /dev/null | grep -q {trace} \
         && grep resourceLogs /root/backend/out/telemetry.json | grep -q {trace} \
         && grep resourceMetrics /root/backend/out/telemetry.json | grep {CLIENT} | grep -q http_client_request_duration_seconds; \
         do sleep 2; done'"
    ));

    assert_eq!(features, 200, "{capabilities}");
    let capabilities: Value = serde_json::from_str(&capabilities).expect("the capabilities");
    assert_eq!(capabilities["features"]["client_telemetry"], true);
    for taken in sent {
        assert_eq!(taken, (200, "{}".to_owned()));
    }
    assert!(
        received.status.success(),
        "{}\nThe backend's log:\n{}\nThe collector's log:\n{}",
        lossy(&received),
        deployment
            .server
            .shell_ok("docker logs --tail 10 backend 2>&1"),
        deployment
            .server
            .shell_ok("docker logs --tail 30 deployment-collector-managed-1 2>&1")
    );
}
