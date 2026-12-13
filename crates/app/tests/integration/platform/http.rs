//! The request pipeline, through the API's routes and a few fixture routes registered the way
//! a module registers its own.

use std::{collections::BTreeMap, io, net::SocketAddr, sync::Arc, time::Duration};

use http::{Method, StatusCode};
use platform::telemetry::testing::{self, Point, spans::EndedSpans};
use serde_json::{Value, json};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    task::JoinHandle,
};

use crate::support::{
    Api, Options, TestDatabase, WAITING_ON_A_LOCK, announcements,
    api::{self, Response},
    execute_on,
    fixtures::{self, Gate},
    queries_wait_on_locks, query_waits_on_a_lock, streams, users, workspaces,
};

/// A valid inbound trace context, sampled.
const TRACEPARENT: &str = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";

/// The trace ID, span ID and flags in a response's `server-timing`.
fn trace_context(response: &Response) -> (String, String, String) {
    let value = response.header("server-timing");
    assert!(
        value.starts_with("trace;desc="),
        "not a trace entry: {value}"
    );
    let traceparent = &value["trace;desc=".len()..];
    let parts: Vec<&str> = traceparent.split('-').collect();
    assert_eq!(parts.len(), 4, "{traceparent}");
    assert_eq!(parts[0], "00");
    (
        parts[1].to_owned(),
        parts[2].to_owned(),
        parts[3].to_owned(),
    )
}

/// Asserts that the response is the problem `code` with `status`, and returns it.
fn problem(response: &Response, status: StatusCode, code: &str) -> Value {
    assert_eq!(response.status, status);
    assert_eq!(response.header("content-type"), "application/problem+json");
    let problem = response.json();
    assert_eq!(problem["type"], format!("/problems/{code}"));
    assert_eq!(problem["status"], status.as_u16());
    assert_eq!(problem["code"], code);
    assert_eq!(problem["trace_id"], trace_context(response).0);
    problem
}

#[tokio::test]
async fn platform_040_a_path_that_does_not_exist_answers_a_not_found_problem() {
    let api = Api::new().await;

    let response = api.get("/v1/nothing-here").send().await;

    let not_found = problem(&response, StatusCode::NOT_FOUND, "request.not_found");
    assert_eq!(not_found["title"], "Not found");
    assert!(not_found.get("detail").is_none());
}

#[tokio::test]
async fn platform_040_an_internal_error_answers_the_fixed_problem_and_nothing_else() {
    let api = Api::with(Options::routes(fixtures::routes(Arc::default()))).await;

    let response = api.get("/v1/broken").send().await;

    let internal = problem(
        &response,
        StatusCode::INTERNAL_SERVER_ERROR,
        "request.internal_error",
    );
    assert_eq!(internal["title"], "Internal error");
    let members: Vec<&String> = internal.as_object().unwrap().keys().collect();
    assert_eq!(members, ["code", "status", "title", "trace_id", "type"]);
    assert!(!String::from_utf8_lossy(&response.body).contains("disk"));
}

#[tokio::test]
async fn platform_041_every_response_carries_its_trace_context() {
    let api = Api::new().await;

    for path in ["/v1/capabilities", "/v1/nothing-here"] {
        let response = api.get(path).send().await;

        let (trace, span, flags) = trace_context(&response);
        assert_eq!(trace.len(), 32, "{path}");
        assert_ne!(trace, "0".repeat(32), "{path}");
        assert_eq!(span.len(), 16, "{path}");
        assert_eq!(flags, "01", "every request is sampled (OBS-08)");
    }
}

#[tokio::test]
async fn platform_115_every_answer_of_the_server_carries_the_time_at_which_it_answered() {
    let db = TestDatabase::migrated().await;
    let server = db.serve(&[]).await;
    // The database's clock, which ends a session's tokens, and runs on the tests' host as the
    // server does (CODE-06).
    let clock = "date_trunc('second', clock_timestamp())";

    // A route's answer, the router's own, a probe's, and one that the server refuses itself.
    for path in [
        "/v1/capabilities",
        "/v1/no-such-route",
        "/health/live",
        "/v1/capabilities and more",
    ] {
        let before = db.owner_reads(&format!("SELECT {clock}::text")).await;
        let answer = server.request("GET", path, &[]).await;
        let after = db.owner_reads(&format!("SELECT {clock}::text")).await;

        let date = answer.lines().find_map(|line| line.strip_prefix("date: "));
        assert!(date.is_some(), "{path}: no date in {answer}");
        let date = date.unwrap();
        // Written as RFC 9110 writes it, `Thu, 10 Dec 2026 15:31:03 GMT`, in the second that the
        // request took.
        let read = db
            .owner_reads(&format!(
                "SELECT (to_char('{date}'::timestamptz AT TIME ZONE 'UTC', \
                 'Dy, DD Mon YYYY HH24:MI:SS \"GMT\"') = '{date}' \
                 AND '{date}'::timestamptz BETWEEN '{}' AND '{}')::text",
                before[0], after[0]
            ))
            .await;
        assert_eq!(read, ["true"], "{path}: {date}, {before:?} to {after:?}");
    }
}

#[tokio::test]
async fn platform_041_a_valid_traceparent_continues_its_trace() {
    let api = Api::new().await;

    let response = api
        .get("/v1/capabilities")
        .header("traceparent", TRACEPARENT)
        .send()
        .await;

    let (trace, span, flags) = trace_context(&response);
    assert_eq!(trace, "0af7651916cd43dd8448eb211c80319c");
    assert_ne!(
        span, "b7ad6b7169203331",
        "the server's span is a child of the caller's"
    );
    assert_eq!(flags, "01");
}

#[tokio::test]
async fn platform_041_an_unsampled_traceparent_is_still_sampled() {
    let api = Api::new().await;

    // No flag set, and every flag but `sampled`.
    for flags in ["00", "fe"] {
        let unsampled = TRACEPARENT.replace("-01", &format!("-{flags}"));

        let response = api
            .get("/v1/capabilities")
            .header("traceparent", &unsampled)
            .send()
            .await;

        let (trace, _, answered) = trace_context(&response);
        assert_eq!(trace, "0af7651916cd43dd8448eb211c80319c", "{flags}");
        assert_eq!(answered, "01", "{flags}");
    }
}

#[tokio::test]
async fn platform_041_an_invalid_traceparent_starts_a_new_trace() {
    let api = Api::new().await;

    let response = api
        .get("/v1/capabilities")
        .header("traceparent", "00-not-a-trace-01")
        .send()
        .await;

    let (trace, _, _) = trace_context(&response);
    assert_ne!(trace, "0af7651916cd43dd8448eb211c80319c");
    assert_ne!(trace, "0".repeat(32));
}

#[tokio::test]
async fn platform_043_a_method_the_path_does_not_serve_answers_405_with_allow() {
    let api = Api::new().await;

    let response = api.request(Method::POST, "/v1/capabilities").send().await;

    problem(
        &response,
        StatusCode::METHOD_NOT_ALLOWED,
        "request.method_not_allowed",
    );
    assert_eq!(response.header("allow"), "GET,HEAD");
}

#[tokio::test]
async fn platform_043_a_method_that_a_health_probe_does_not_serve_answers_405_with_allow() {
    let api = Api::new().await;

    for path in ["/health/live", "/health/ready"] {
        let response = api.request(Method::POST, path).send().await;

        problem(
            &response,
            StatusCode::METHOD_NOT_ALLOWED,
            "request.method_not_allowed",
        );
        assert_eq!(response.header("allow"), "GET,HEAD", "{path}");
    }
}

#[tokio::test]
async fn platform_045_an_undocumented_query_parameter_answers_400() {
    let api = Api::new().await;

    let response = api.get("/v1/capabilities?verbose=true").send().await;

    let unknown = problem(&response, StatusCode::BAD_REQUEST, "request.invalid_query");
    let message = "The route takes no query parameter of this name.";
    assert_eq!(
        unknown["errors"],
        serde_json::json!([{ "field": "/verbose", "code": "unknown", "message": message }])
    );
    let ada = users::register(&api, "ada@example.com").await;
    let response = api
        .get("/v1/workspaces?limit=5&sort=name&page=2")
        .bearer(&ada.access)
        .send()
        .await;
    let unknown = problem(&response, StatusCode::BAD_REQUEST, "request.invalid_query");
    assert_eq!(
        unknown["errors"],
        serde_json::json!([
            { "field": "/page", "code": "unknown", "message": message },
            { "field": "/sort", "code": "unknown", "message": message },
        ])
    );
}

#[tokio::test]
async fn platform_045_a_head_request_is_checked_like_its_get() {
    let api = Api::new().await;

    let response = api
        .request(Method::HEAD, "/v1/capabilities?verbose=true")
        .send()
        .await;

    assert_eq!(response.status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn platform_045_an_unlisted_name_is_refused_before_any_value_is_read() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let listed = |query: &'static str| {
        api.get(&format!("/v1/workspaces?{query}"))
            .bearer(&ada.access)
            .send()
    };

    let beside_an_unlisted_name = listed("limit=0&nope=1").await;
    let alone = listed("limit=0").await;

    problem(
        &beside_an_unlisted_name,
        StatusCode::BAD_REQUEST,
        "request.invalid_query",
    );
    assert_eq!(
        beside_an_unlisted_name.refused_parameters(),
        [("/nope".to_owned(), "unknown".to_owned())]
    );
    problem(&alone, StatusCode::BAD_REQUEST, "request.invalid_query");
    assert_eq!(
        alone.refused_parameters(),
        [("/limit".to_owned(), "out_of_range".to_owned())]
    );
}

#[tokio::test]
async fn platform_045_a_documented_query_parameter_passes() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;

    let response = api
        .get("/v1/workspaces?limit=5")
        .bearer(&ada.access)
        .send()
        .await;

    assert_eq!(response.status, StatusCode::OK);
}

#[tokio::test]
async fn platform_045_a_query_parameter_named_as_a_path_parameter_or_a_header_is_refused() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let acme = workspaces::arrange(api.database(), "Acme", &[(&ada.user_id, "owner")]).await;

    // The rename's documentation lists `workspace_id` in its path and `If-Match` among its
    // headers.
    let response = api
        .patch(
            &format!("/v1/workspaces/{acme}?workspace_id={acme}&If-Match=%221%22"),
            &json!({ "name": "Renamed" }),
        )
        .bearer(&ada.access)
        .send()
        .await;

    assert_eq!(
        response.refused_parameters(),
        [
            ("/If-Match".to_owned(), "unknown".to_owned()),
            ("/workspace_id".to_owned(), "unknown".to_owned()),
        ]
    );
}

#[tokio::test]
async fn platform_092_a_json_body_that_names_a_member_twice_answers_400() {
    let api = Api::new().await;
    let twice = format!(
        r#"{{"email": "ada@example.com", "password": "{}", "name": "Ada", "name": "Grace"}}"#,
        users::PASSWORD
    );

    let response = api
        .request(Method::POST, "/v1/users")
        .header("content-type", "application/json")
        .body(twice)
        .send()
        .await;

    problem(&response, StatusCode::BAD_REQUEST, "request.invalid_body");
}

#[tokio::test]
async fn platform_092_a_merge_patch_that_names_a_member_twice_answers_400() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;

    let response = api
        .request(Method::PATCH, "/v1/users/me")
        .header("content-type", "application/merge-patch+json")
        .body(r#"{"name": "Ada", "name": "Grace"}"#)
        .bearer(&ada.access)
        .send()
        .await;

    problem(&response, StatusCode::BAD_REQUEST, "request.invalid_body");
    let name = api.get("/v1/users/me").bearer(&ada.access).send().await;
    assert_eq!(name.json()["name"], "Ada Lovelace");
}

#[tokio::test]
async fn platform_092_a_query_parameter_given_twice_keeps_its_last_value() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let listed = |query: &'static str| {
        api.get(&format!("/v1/workspaces?{query}"))
            .bearer(&ada.access)
            .send()
    };

    // A limit of 0 is refused (PLATFORM-046), so each answer shows which value was read.
    let last_is_valid = listed("limit=0&limit=5").await;
    let last_is_refused = listed("limit=5&limit=0").await;

    assert_eq!(last_is_valid.status, StatusCode::OK);
    let refused = problem(
        &last_is_refused,
        StatusCode::BAD_REQUEST,
        "request.invalid_query",
    );
    assert_eq!(refused["errors"][0]["field"], "/limit");
}

#[tokio::test]
async fn platform_092_a_header_on_several_lines_is_read_by_its_first() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let grace = users::register(&api, "grace@example.com").await;
    let me =
        |first: &str, second: &str| api.get("/v1/users/me").bearer(first).bearer(second).send();
    let renamed = |first: &'static str, second: &'static str| {
        api.request(Method::PATCH, "/v1/users/me")
            .header("content-type", first)
            .header("content-type", second)
            .body(r#"{"name": "Ada"}"#)
            .bearer(&ada.access)
            .send()
    };

    let as_ada = me(&ada.access, &grace.access).await;
    let as_no_one = me("unknown", &ada.access).await;
    let as_a_patch = renamed("application/merge-patch+json", "text/plain").await;
    let as_text = renamed("text/plain", "application/merge-patch+json").await;

    assert_eq!(as_ada.status, StatusCode::OK);
    assert_eq!(as_ada.json()["email"], "ada@example.com");
    problem(
        &as_no_one,
        StatusCode::UNAUTHORIZED,
        "request.unauthenticated",
    );
    assert_eq!(as_a_patch.status, StatusCode::OK);
    problem(&as_text, StatusCode::BAD_REQUEST, "request.invalid_body");
}

#[tokio::test]
async fn platform_092_a_cookie_named_first_on_a_line_with_a_byte_outside_ascii_is_no_token() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;

    let response = api
        .get("/v1/users/me")
        .header("cookie", "__Host-access_token=café")
        .header("cookie", &format!("__Host-access_token={}", ada.access))
        .send()
        .await;

    problem(
        &response,
        StatusCode::UNAUTHORIZED,
        "request.unauthenticated",
    );
}

#[tokio::test]
async fn platform_048_a_body_over_the_limit_answers_413_before_it_is_read() {
    let api = Api::new().await;
    let limit = 64 * 1024;

    let over = api
        .get("/v1/capabilities")
        .header("content-length", &(limit + 1).to_string())
        .body(vec![b'x'; limit + 1])
        .send()
        .await;
    let at = api
        .get("/v1/capabilities")
        .header("content-length", &limit.to_string())
        .body(vec![b'x'; limit])
        .send()
        .await;

    problem(
        &over,
        StatusCode::PAYLOAD_TOO_LARGE,
        "request.payload_too_large",
    );
    assert_eq!(at.status, StatusCode::OK);
}

#[tokio::test]
async fn platform_042_a_request_past_its_timeout_answers_503() {
    let gate = Arc::new(Gate::default());
    let api = Api::with(Options::routes(fixtures::routes(gate.clone()))).await;
    let entered = gate.entered.notified();
    let request = tokio::spawn({
        let api = api.clone();
        async move { api.get("/v1/gate").send().await }
    });
    entered.await;
    // Paused once the request waits in its handler, after its rate limit's count in the
    // database, so tokio's time runs straight to the route's timeout, the only timer left.
    tokio::time::pause();

    let response = request.await.unwrap();

    problem(
        &response,
        StatusCode::SERVICE_UNAVAILABLE,
        "request.timed_out",
    );
    assert_eq!(response.header("retry-after"), "1");
}

#[tokio::test]
async fn platform_042_a_user_route_and_a_workspace_route_time_out_by_their_groups_default() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let db = api.database();
    let acme = workspaces::arrange(db, "Acme", &[(&ada.user_id, "owner")]).await;
    // The routes' reads wait for the tables that the test holds, until it gives them up.
    let mut held = db
        .holding("LOCK TABLE users, workspaces IN ACCESS EXCLUSIVE MODE")
        .await;
    let send = |path: String| {
        let (api, access) = (api.clone(), ada.access.clone());
        tokio::spawn(async move { api.get(&path).bearer(&access).send().await })
    };
    let user = send("/v1/users/me".to_owned());
    let workspace = send(format!("/v1/workspaces/{acme}"));
    queries_wait_on_locks(db, 2).await;
    // Paused once both wait on the database for what the test holds back, then moved on by the
    // groups' default, 10 seconds, past each timeout, which started before the pause. The test
    // yields, rather than waiting, so the runtime moves the clock no further: under a longer
    // timeout, the requests would wait until the database ends their statements, and answer
    // otherwise.
    tokio::time::pause();
    tokio::time::advance(std::time::Duration::from_secs(10)).await;
    while !(user.is_finished() && workspace.is_finished()) {
        tokio::task::yield_now().await;
    }

    for response in [user.await.unwrap(), workspace.await.unwrap()] {
        problem(
            &response,
            StatusCode::SERVICE_UNAVAILABLE,
            "request.timed_out",
        );
        assert_eq!(response.header("retry-after"), "1");
    }
    execute_on(&mut held, "ROLLBACK").await;
}

#[tokio::test]
async fn platform_039_a_request_beyond_the_limit_answers_503_with_retry_after() {
    let gate = Arc::new(Gate::default());
    let api = Api::with(
        Options::routes(fixtures::routes(gate.clone())).set("MAX_CONCURRENT_REQUESTS", 1),
    )
    .await;
    let entered = gate.entered.notified();
    let held = tokio::spawn({
        let api = api.clone();
        async move { api.get("/v1/gate").send().await.status }
    });
    entered.await;

    let refused = api.get("/v1/capabilities").send().await;

    problem(
        &refused,
        StatusCode::SERVICE_UNAVAILABLE,
        "request.overloaded",
    );
    assert_eq!(refused.header("retry-after"), "1");
    gate.release.notify_one();
    assert_eq!(held.await.unwrap(), StatusCode::NO_CONTENT);
    let served = api.get("/v1/capabilities").send().await;
    assert_eq!(served.status, StatusCode::OK);
}

#[tokio::test]
async fn platform_038_the_probes_bypass_load_shedding_and_answer_a_plain_status() {
    let gate = Arc::new(Gate::default());
    let api = Api::with(
        Options::routes(fixtures::routes(gate.clone())).set("MAX_CONCURRENT_REQUESTS", 1),
    )
    .await;
    let entered = gate.entered.notified();
    let held = tokio::spawn({
        let api = api.clone();
        async move { api.get("/v1/gate").send().await.status }
    });
    entered.await;

    let live = api.get("/health/live").send().await;
    let ready = api.get("/health/ready").send().await;

    assert_eq!(live.status, StatusCode::OK);
    assert_eq!(live.json(), json!({"status": "alive"}));
    assert_eq!(ready.status, StatusCode::OK);
    assert_eq!(ready.json(), json!({"status": "ready"}));
    gate.release.notify_one();
    held.await.unwrap();
}

#[tokio::test]
async fn platform_038_the_probes_bypass_the_route_groups_body_limit() {
    let api = Api::new().await;
    let over = 64 * 1024 + 1;

    let live = api
        .get("/health/live")
        .header("content-length", &over.to_string())
        .body(vec![b'x'; over])
        .send()
        .await;

    assert_eq!(live.status, StatusCode::OK);
}

#[tokio::test]
async fn err_12_a_panic_answers_the_internal_problem() {
    let api = Api::with(Options::routes(fixtures::routes(Arc::default()))).await;

    let response = api.get("/v1/panic").send().await;

    let internal = problem(
        &response,
        StatusCode::INTERNAL_SERVER_ERROR,
        "request.internal_error",
    );
    assert!(internal.get("detail").is_none());
    assert!(!String::from_utf8_lossy(&response.body).contains("fixture"));
}

/// Sends `GET /v1/panicking-body` to the API at `address` and reads the status, the headers and
/// the body's first part, then releases `gate`, after which the body's next part panics, and
/// returns what the client read, with how its read of the rest ended.
async fn read_a_panicking_body(address: SocketAddr, gate: &Gate) -> (String, io::Result<usize>) {
    let mut client = TcpStream::connect(address).await.unwrap();
    client
        .write_all(b"GET /v1/panicking-body HTTP/1.1\r\nHost: api\r\nConnection: close\r\n\r\n")
        .await
        .unwrap();
    let mut received = Vec::new();
    let mut buffer = [0; 1024];
    while !String::from_utf8_lossy(&received).contains("the first part") {
        let read = client.read(&mut buffer).await.unwrap();
        assert!(read > 0, "{}", String::from_utf8_lossy(&received));
        received.extend_from_slice(&buffer[..read]);
    }
    gate.release.notify_one();
    let ended = client.read_to_end(&mut received).await;
    (String::from_utf8_lossy(&received).into_owned(), ended)
}

#[tokio::test]
async fn err_12_a_panic_while_a_body_is_read_ends_the_connection_and_is_logged() {
    let gate = Arc::new(Gate::default());
    let (_database, address) = api::served(Options::routes(fixtures::routes(gate.clone()))).await;

    let (received, ended) = read_a_panicking_body(address, &gate).await;

    assert!(received.starts_with("HTTP/1.1 200"), "{received}");
    // The connection ends without the chunk of no bytes that ends a chunked body.
    assert!(
        ended.is_ok()
            || matches!(&ended, Err(error) if error.kind() == io::ErrorKind::ConnectionReset),
        "{ended:?}"
    );
    assert!(!received.ends_with("0\r\n\r\n"), "{received}");
    let lines = testing::logged_on_this_thread();
    let panicked: Vec<&Value> = lines
        .iter()
        .filter(|line| line["message"] == "panicked")
        .collect();
    assert_eq!(panicked.len(), 1, "{lines:#?}");
    assert_eq!(panicked[0]["level"], "ERROR");
    assert_eq!(
        panicked[0]["exception.message"],
        "the fixture's body panicked"
    );
    let completed: Vec<&Value> = lines
        .iter()
        .filter(|line| line["http.route"] == "/v1/panicking-body")
        .collect();
    assert_eq!(completed.len(), 1, "{lines:#?}");
    assert_eq!(completed[0]["http.response.status_code"], 200);
}

#[tokio::test]
async fn err_12_a_panic_while_a_body_is_read_leaves_the_request_s_span_its_status() {
    let spans = EndedSpans::default();
    let gate = Arc::new(Gate::default());
    let (_database, address) = api::served(Options::routes(fixtures::routes(gate.clone()))).await;
    // The spans that the test's runtime opens while the client reads, the server's tasks' among
    // them.
    let on_this_thread = tracing::dispatcher::set_default(&spans.dispatch());

    let (received, _) = read_a_panicking_body(address, &gate).await;
    drop(on_this_thread);

    assert!(received.starts_with("HTTP/1.1 200"), "{received}");
    assert_eq!(
        spans.attributes("GET /v1/panicking-body", "http.response.status_code"),
        [Some("200".to_owned())]
    );
}

#[tokio::test]
async fn platform_044_a_panic_leaves_its_error_line_to_the_panic_hook() {
    let api = Api::with(Options::routes(fixtures::routes(Arc::default()))).await;

    let response = api.get("/v1/panic").send().await;

    // The tests' telemetry installs the API's panic hook (ERR-12), whose line comes first; the
    // request log writes only its completion line.
    let (trace, _, _) = trace_context(&response);
    let lines = testing::logged(&trace);
    let levels: Vec<&Value> = lines.iter().map(|line| &line["level"]).collect();
    assert_eq!(levels, ["ERROR", "INFO"], "{lines:#?}");
    assert_eq!(lines[0]["message"], "panicked");
    assert_eq!(lines[1]["http.response.status_code"], 500);
}

#[tokio::test]
async fn sec_12_every_response_carries_the_security_headers() {
    let api = Api::new().await;
    let ada = users::register(&api, "ada@example.com").await;
    let mut answers = Vec::new();

    for path in [
        "/v1/capabilities",
        "/v1/nothing-here",
        "/health/live",
        "/health/ready",
    ] {
        answers.push((path, api.get(path).send().await.headers));
    }
    let stream = streams::connect(&api, &ada.access, None).await;
    answers.push((streams::PATH, stream.headers().clone()));

    for (path, headers) in &answers {
        let header = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
        assert_eq!(header("x-content-type-options"), Some("nosniff"), "{path}");
        assert_eq!(header("referrer-policy"), Some("no-referrer"), "{path}");
        assert_eq!(header("cache-control"), Some("no-store"), "{path}");
        assert_eq!(
            header("content-security-policy"),
            Some("default-src 'none'; base-uri 'none'; frame-ancestors 'none'"),
            "{path}"
        );
    }
}

#[tokio::test]
async fn platform_044_a_request_writes_one_completion_line() {
    let api = Api::new().await;

    let response = api.get("/v1/capabilities").send().await;

    let (trace, _, _) = trace_context(&response);
    let lines = testing::logged(&trace);
    assert_eq!(lines.len(), 1, "{lines:#?}");
    let line = &lines[0];
    assert_eq!(line["level"], "INFO");
    assert_eq!(line["message"], "request completed");
    assert_eq!(line["http.request.method"], "GET");
    assert_eq!(line["http.route"], "/v1/capabilities");
    assert_eq!(line["http.response.status_code"], 200);
    assert!(line["request.duration"].as_f64().unwrap() >= 0.0);
}

#[tokio::test]
async fn platform_044_a_4xx_writes_nothing_above_info() {
    let api = Api::new().await;

    let response = api.get("/v1/nothing-here").send().await;

    let (trace, _, _) = trace_context(&response);
    let lines = testing::logged(&trace);
    assert_eq!(lines.len(), 1, "{lines:#?}");
    assert_eq!(lines[0]["level"], "INFO");
    assert_eq!(lines[0]["http.response.status_code"], 404);
    assert!(lines[0].get("http.route").is_none(), "no route matched");
}

#[tokio::test]
async fn platform_044_a_5xx_writes_one_error_line_with_its_cause_chain() {
    let api = Api::with(Options::routes(fixtures::routes(Arc::default()))).await;

    let response = api.get("/v1/broken").send().await;

    let (trace, _, _) = trace_context(&response);
    let lines = testing::logged(&trace);
    let levels: Vec<&Value> = lines.iter().map(|line| &line["level"]).collect();
    assert_eq!(levels, ["ERROR", "INFO"], "{lines:#?}");
    assert_eq!(lines[0]["message"], "request failed");
    assert_eq!(lines[0]["error.type"], "request.internal_error");
    assert_eq!(
        lines[0]["exception.message"],
        "internal error: the disk is gone"
    );
    assert_eq!(lines[1]["http.response.status_code"], 500);
}

#[tokio::test]
async fn platform_044_a_503_of_a_feature_turned_off_writes_no_error_line() {
    let api = Api::without_email().await;

    let response = api
        .post(
            "/v1/password-resets",
            &json!({ "email": "ada@example.com" }),
        )
        .send()
        .await;

    problem(
        &response,
        StatusCode::SERVICE_UNAVAILABLE,
        "request.feature_disabled",
    );
    let (trace, _, _) = trace_context(&response);
    let lines = testing::logged(&trace);
    let levels: Vec<&Value> = lines.iter().map(|line| &line["level"]).collect();
    assert_eq!(levels, ["INFO"], "{lines:#?}");
    assert_eq!(lines[0]["http.response.status_code"], 503);
}

/// Sends `method` to `/v1/gate` of the API at `address`, which holds the request in `gate`, then
/// closes the client's side of the connection, and returns what the client read before the
/// server closed the other side. The server closes it in the step that drops the request's work,
/// on the test's runtime, which runs the server's tasks.
async fn closed_while_waiting(address: SocketAddr, gate: &Gate, method: &str) -> Vec<u8> {
    let entered = gate.entered.notified();
    let mut client = TcpStream::connect(address).await.unwrap();
    client
        .write_all(format!("{method} /v1/gate HTTP/1.1\r\nHost: api\r\n\r\n").as_bytes())
        .await
        .unwrap();
    entered.await;
    client.shutdown().await.unwrap();
    let mut received = Vec::new();
    client.read_to_end(&mut received).await.unwrap();
    received
}

#[tokio::test]
async fn platform_044_a_request_that_ends_before_any_response_writes_its_line_without_a_status() {
    let gate = Arc::new(Gate::default());
    let (_database, address) = api::served(Options::routes(fixtures::routes(gate.clone()))).await;

    let received = closed_while_waiting(address, &gate, "GET").await;

    assert!(
        received.is_empty(),
        "{}",
        String::from_utf8_lossy(&received)
    );
    // The lines of the test's runtime, which runs the server's tasks.
    let lines: Vec<Value> = testing::logged_on_this_thread()
        .into_iter()
        .filter(|line| line["http.route"] == "/v1/gate")
        .collect();
    assert_eq!(lines.len(), 1, "{lines:#?}");
    let line = &lines[0];
    assert_eq!(line["level"], "INFO");
    assert_eq!(line["message"], "request completed");
    assert_eq!(line["http.request.method"], "GET");
    assert_eq!(line["error.type"], "ended_before_response");
    assert!(line.get("http.response.status_code").is_none(), "{line}");
    assert!(line["request.duration"].as_f64().is_some(), "{line}");
    assert!(line.get("trace_id").is_some(), "{line}");
}

#[tokio::test]
async fn platform_067_a_request_that_ends_before_any_response_records_its_duration_without_a_status()
 {
    let gate = Arc::new(Gate::default());
    let (_database, address) = api::served(Options::routes(fixtures::routes(gate.clone()))).await;

    let received = closed_while_waiting(address, &gate, "HEAD").await;

    assert!(
        received.is_empty(),
        "{}",
        String::from_utf8_lossy(&received)
    );
    // No other test sends `HEAD` to the gate, so its points are this test's alone (TEST-07).
    let points: Vec<Point> = testing::recorded("http.server.request.duration")
        .into_iter()
        .filter(|point| {
            point.labels.get("http.route").map(String::as_str) == Some("/v1/gate")
                && point.labels.get("http.request.method").map(String::as_str) == Some("HEAD")
        })
        .collect();
    let labels: BTreeMap<String, String> = [
        ("error.type", "ended_before_response"),
        ("http.request.method", "HEAD"),
        ("http.route", "/v1/gate"),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_owned(), value.to_owned()))
    .collect();
    assert_eq!(points.len(), 1, "{points:#?}");
    assert_eq!(points[0].labels, labels);
    assert_eq!(points[0].count, Some(1));
}

#[tokio::test]
async fn platform_067_a_request_that_ends_before_any_response_gives_its_span_the_error_type_alone()
{
    let spans = EndedSpans::default();
    let gate = Arc::new(Gate::default());
    let (_database, address) = api::served(Options::routes(fixtures::routes(gate.clone()))).await;
    // The spans that the test's runtime opens from here on, the server's tasks' among them.
    let _spans = tracing::dispatcher::set_default(&spans.dispatch());

    closed_while_waiting(address, &gate, "GET").await;

    let name = "GET /v1/gate";
    assert_eq!(
        spans.attributes(name, "error.type"),
        [Some("ended_before_response".to_owned())]
    );
    assert_eq!(spans.attributes(name, "http.response.status_code"), [None]);
    assert_eq!(spans.statuses(name), ["unset"]);
}

#[tokio::test]
async fn platform_097_a_request_that_a_foreign_key_failed_answers_401_once_its_caller_is_gone() {
    let api = Api::with(Options::routes(announcements::routes())).await;
    let ada = users::register(&api, "ada@example.com").await;
    let db = api.database();
    // A deletion of the account that holds the user's row, and their sessions with it.
    let mut deletion = db
        .holding(&format!("DELETE FROM users WHERE id = '{}'", ada.user_id))
        .await;

    // An event to its caller, whose row names them.
    let announced = api.spawn(
        Method::POST,
        "/v1/announcements",
        &ada.access,
        Some(json!({ "count": 1 })),
    );
    queries_wait_on_locks(db, 1).await;
    execute_on(&mut deletion, "COMMIT").await;
    let (status, body) = announced.await.unwrap();

    // The insert met the foreign key once the user was gone, and their session with them.
    assert_eq!(status, 401);
    assert_eq!(body["code"], "request.unauthenticated");
    let trace = body["trace_id"].as_str().unwrap();
    let levels: Vec<Value> = testing::logged(trace)
        .into_iter()
        .map(|line| line["level"].clone())
        .collect();
    assert_eq!(levels, ["INFO"]);
}

#[tokio::test]
async fn platform_097_a_foreign_key_s_failure_stays_an_internal_error_while_the_session_lasts() {
    let api = Api::with(Options::routes(fixtures::routes(Arc::default()))).await;
    let ada = users::register(&api, "ada@example.com").await;

    let response = api
        .request(Method::POST, "/v1/orphan")
        .bearer(&ada.access)
        .send()
        .await;

    problem(
        &response,
        StatusCode::INTERNAL_SERVER_ERROR,
        "request.internal_error",
    );
    let (trace, _, _) = trace_context(&response);
    let levels: Vec<Value> = testing::logged(&trace)
        .into_iter()
        .map(|line| line["level"].clone())
        .collect();
    assert_eq!(levels, ["ERROR", "INFO"]);
}

#[tokio::test]
async fn platform_097_an_internal_error_that_no_foreign_key_caused_stays_once_the_session_is_gone()
{
    let api = fixtures::api().await;
    let ada = users::register(&api, "ada@example.com").await;
    let db = api.database();
    // The keyed route's insert of its event waits for the events that the test holds, while the
    // test ends Ada's session.
    let mut events = db
        .holding("LOCK TABLE events IN ACCESS EXCLUSIVE MODE")
        .await;
    let failing = api.spawn(
        Method::POST,
        "/v1/keyed",
        &ada.access,
        Some(json!({ "value": "a", "fail": true })),
    );
    query_waits_on_a_lock(db, "INSERT INTO events").await;
    db.owner_executes(&format!(
        "DELETE FROM sessions WHERE user_id = '{}'",
        ada.user_id
    ))
    .await;
    execute_on(&mut events, "ROLLBACK").await;
    let (status, body) = failing.await.unwrap();

    // The route fails once its event is written, which no foreign key refused.
    assert_eq!(status, 500);
    assert_eq!(body["code"], "request.internal_error");
}

/// How many failed checks of a session the process has counted as ignored errors (ERR-11).
fn ignored_rechecks() -> f64 {
    testing::recorded("platform.errors_ignored")
        .into_iter()
        .filter(|point| {
            point.labels.get("error.type").map(String::as_str) == Some("session_recheck_failed")
        })
        .map(|point| point.value)
        .sum()
}

/// Sends `POST /v1/orphan` with `access`, and returns the request once the check of the session
/// that follows its insert's failure waits for the sessions, which the test holds until it calls
/// what this returns beside the request.
async fn orphan_checked_while_the_sessions_are_held(
    api: &Api,
    access: &str,
) -> (JoinHandle<Response>, impl AsyncFnOnce()) {
    let db = api.database();
    // The orphan's insert waits for the events that the test holds, so that the test holds the
    // sessions too before the insert fails, and the check of the session waits for them.
    let mut events = db
        .holding("LOCK TABLE events IN ACCESS EXCLUSIVE MODE")
        .await;
    let orphan = tokio::spawn({
        let (api, access) = (api.clone(), access.to_owned());
        async move {
            api.request(Method::POST, "/v1/orphan")
                .bearer(&access)
                .send()
                .await
        }
    });
    query_waits_on_a_lock(db, "INSERT INTO events").await;
    let mut sessions = db
        .holding("LOCK TABLE sessions IN ACCESS EXCLUSIVE MODE")
        .await;
    execute_on(&mut events, "ROLLBACK").await;
    query_waits_on_a_lock(db, "FROM sessions").await;
    (orphan, async move || {
        execute_on(&mut sessions, "ROLLBACK").await
    })
}

/// The `exception.message` of the failed check that `response` wrote, once it asserts that the
/// response is the internal error, whose lines are the check's `WARN` line, then its own `ERROR`
/// line and its completion line.
fn failed_check(response: &Response) -> String {
    problem(
        response,
        StatusCode::INTERNAL_SERVER_ERROR,
        "request.internal_error",
    );
    let (trace, _, _) = trace_context(response);
    let lines = testing::logged(&trace);
    let levels: Vec<&Value> = lines.iter().map(|line| &line["level"]).collect();
    assert_eq!(levels, ["WARN", "ERROR", "INFO"], "{lines:#?}");
    assert_eq!(lines[0]["error.type"], "session_recheck_failed");
    lines[0]["exception.message"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn platform_097_a_check_of_the_session_that_fails_or_outlasts_its_bound_leaves_the_internal_error()
 {
    let api = Api::with(Options::routes(fixtures::routes(Arc::default()))).await;
    let ada = users::register(&api, "ada@example.com").await;
    let db = api.database();
    // Both cases are one test's, so that only this test's own code records the label of their
    // count, `session_recheck_failed` (TEST-07).
    let before = ignored_rechecks();

    // The check's query fails: the administrator cancels it while it waits, within its bound.
    let (failing, release) = orphan_checked_while_the_sessions_are_held(&api, &ada.access).await;
    db.admin_executes(&format!(
        "SELECT pg_cancel_backend(pid) FROM pg_stat_activity WHERE datname = '{}' \
         AND {} AND query LIKE '%FROM sessions%'",
        db.name(),
        WAITING_ON_A_LOCK
    ))
    .await;
    let failed = failing.await.unwrap();
    release().await;
    // The bound is 5 seconds: short of it, the check still waits. Past it, the test frees the
    // sessions, which lets the check answer, too late.
    let (late, release) = orphan_checked_while_the_sessions_are_held(&api, &ada.access).await;
    api.clock().advance(Duration::from_millis(4_999));
    tokio::task::yield_now().await;
    let waited = !late.is_finished();
    api.clock().advance(Duration::from_millis(1));
    release().await;
    let outlasted = late.await.unwrap();

    let cancelled = failed_check(&failed);
    assert!(
        cancelled.contains("canceling statement due to user request"),
        "{cancelled}"
    );
    assert!(
        waited,
        "the request answered before its check's bound passed"
    );
    assert_eq!(
        failed_check(&outlasted),
        "internal error: the check of the session wasn't answered within 5 seconds"
    );
    assert_eq!(ignored_rechecks(), before + 2.0);
}

#[tokio::test]
async fn platform_052_development_serves_the_api_reference_of_the_running_code() {
    let api = Api::with(Options::default().set("ENVIRONMENT", "development")).await;

    let page = api.get("/docs").send().await;
    let document = api.get("/docs/openapi.json").send().await;
    // Each is in a route group, as a builder's route is (OPS-07, API-09).
    let queried = api.get("/docs?theme=dark").send().await;

    assert_eq!(page.status, StatusCode::OK);
    assert_eq!(page.header("content-type"), "text/html; charset=utf-8");
    let html = String::from_utf8(page.body.clone()).unwrap();
    for pinned in [
        "https://cdn.jsdelivr.net/npm/swagger-ui-dist@5.34.0/swagger-ui-bundle.js\" integrity=\"sha384-",
        "https://cdn.jsdelivr.net/npm/swagger-ui-dist@5.34.0/swagger-ui.css\" integrity=\"sha384-",
        "url: \"/docs/openapi.json\"",
        "validatorUrl: null",
    ] {
        assert!(html.contains(pinned), "{pinned}");
    }
    // The page's policy, which names the page's own script, the one inline, by the base64 of its
    // SHA-256 hash.
    let script = html
        .rsplit_once("<script>")
        .and_then(|(_, rest)| rest.split_once("</script>"))
        .map(|(script, _)| script)
        .unwrap();
    let hash = data_encoding::BASE64.encode(&platform::hashing::sha256(script.as_bytes()));
    assert_eq!(
        page.header("content-security-policy"),
        format!(
            "default-src 'none'; script-src https://cdn.jsdelivr.net 'sha256-{hash}'; \
             style-src https://cdn.jsdelivr.net 'unsafe-inline'; img-src 'self' data:; \
             connect-src 'self'; base-uri 'none'; frame-ancestors 'none'"
        )
    );
    assert!(page.header("server-timing").starts_with("trace;desc="));
    assert_eq!(document.status, StatusCode::OK);
    assert_eq!(document.header("content-type"), "application/json");
    assert_eq!(&document.json(), api.document());
    problem(&queried, StatusCode::BAD_REQUEST, "request.invalid_query");
}

#[tokio::test]
async fn platform_052_any_other_environment_answers_the_reference_s_paths_with_404() {
    let api = Api::new().await;

    for path in ["/docs", "/docs/openapi.json"] {
        let response = api.get(path).send().await;

        problem(&response, StatusCode::NOT_FOUND, "request.not_found");
    }
}

#[tokio::test]
async fn platform_052_the_development_settings_let_the_reference_s_requests_through_the_cross_site_check()
 {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let example = tokio::fs::read_to_string(format!("{root}/.env.example"))
        .await
        .unwrap();
    let setting = |name: &str| {
        example
            .lines()
            .find_map(|line| line.strip_prefix(&format!("{name}=")))
            .unwrap()
            .to_owned()
    };
    let port = setting("LISTEN_ADDR")
        .rsplit(':')
        .next()
        .unwrap()
        .to_owned();
    let origins = setting("CORS_ALLOWED_ORIGINS");
    let api = Api::with(
        Options::default()
            .set("ENVIRONMENT", "development")
            .set("CORS_ALLOWED_ORIGINS", &origins),
    )
    .await;

    for (n, origin) in [
        format!("http://127.0.0.1:{port}"),
        format!("http://localhost:{port}"),
    ]
    .into_iter()
    .enumerate()
    {
        let registered = api
            .post(
                "/v1/users",
                &users::registration(&format!("reference-{n}@example.com")),
            )
            .header("origin", &origin)
            .send()
            .await;

        assert!(
            origins.split(',').any(|listed| listed.trim() == origin),
            "{origin} isn't in {origins}"
        );
        assert_eq!(
            registered.status,
            StatusCode::CREATED,
            "{}",
            registered.json()
        );
        assert!(registered.header("set-cookie").starts_with("__Host-"));
    }
}
