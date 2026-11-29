//! The layers of the request pipeline, in the order of
//! [architecture §6](../../../../docs/architecture.md#6-request-lifecycle).

use std::{any::Any, sync::Arc, time::Duration};

use axum::{
    Extension, Router,
    body::Body,
    error_handling::HandleErrorLayer,
    extract::{MatchedPath, Request, State},
    http::{HeaderMap, HeaderName, HeaderValue, Method, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::MethodRouter,
};
use http_body_util::Limited;
use opentelemetry::propagation::{Extractor, TextMapPropagator};
use opentelemetry_sdk::propagation::TraceContextPropagator;
use tower::{
    BoxError, ServiceBuilder, limit::GlobalConcurrencyLimitLayer, load_shed::LoadShedLayer,
    timeout::TimeoutLayer,
};
use tower_http::{catch_panic::CatchPanicLayer, set_header::SetResponseHeaderLayer};
use tracing::{Instrument, Span, field::Empty};
use tracing_opentelemetry::OpenTelemetrySpanExt;

use super::{
    browsers::{Origins, cors, cross_site},
    caller::caller_gone,
    client::{TrustedProxies, client},
    completion::Completion,
    docs::QueryNames,
    limits::{IpLimit, ip_limit},
    query::parameter_pointer,
};
// part: client_telemetry
use super::batch::BatchTurns;
// end part: client_telemetry
// part: files
use super::{signed::TakesSignedUrl, upload::UploadTurns};
// end part: files
use crate::{
    authn::{Accepting, Authenticator, Enrolling, Leaving, Verifying},
    authz::Authorizer,
    clock::SharedClock,
    db::ACQUIRE_TIMEOUT,
    errors::{self, ErrorCode, ErrorReport, FieldError, Internal, Problem, RequestError},
    telemetry::{self, names},
};

/// How long a request of the `public`, `user` and `workspace` groups may run: twice the five
/// seconds an operation waits for a pooled connection (OPS-07).
pub(crate) const GROUP_TIMEOUT: Duration = Duration::from_secs(10);

/// The largest body a request of those groups may carry (API-08).
const GROUP_BODY_LIMIT: usize = 64 * 1024;

/// The longest timeout that a route may have, which no route group's exceeds.
const LONGEST_TIMEOUT: Duration = Duration::from_secs(60);

/// The longest that a layer of this stack waits for the database, outside every route's timeout:
/// the IP limit's count, before it, and the check of a caller who is gone, after it, each with its
/// wait for a pooled connection (OPS-07). It is the pool's own wait for one, so a count that the
/// pool keeps waiting fails no sooner than the pool would fail it.
pub(crate) const DATABASE_WAIT: Duration = ACQUIRE_TIMEOUT;

/// The drain's least deadline, and its default, in seconds: the longest timeout that a route may
/// have, plus [`DATABASE_WAIT`] for each of the two waits for the database that a request makes
/// outside that timeout, so a deploy cuts short no request that its route would let finish, but
/// a download, whose bytes stream for as long as its client reads them (OPS-06). The other layers
/// above a route's wait for nothing: load shedding refuses a request that the concurrency limit
/// has no room for.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a few minutes in seconds, far below u32::MAX"
)]
pub(crate) const DRAIN_SECONDS: u32 = LONGEST_TIMEOUT
    .saturating_add(DATABASE_WAIT)
    .saturating_add(DATABASE_WAIT)
    .as_secs() as u32;

// part: files
/// How long an upload may run, its body's transfer, its scan and its write included, as the files
/// spec's "Scanning" shares it out (PLATFORM-074): the longest timeout that a route may have.
pub(crate) const UPLOAD_TIMEOUT: Duration = LONGEST_TIMEOUT;
// end part: files

/// The method of a request whose method HTTP's specifications don't define, and the error type
/// of a 5xx whose error the request log doesn't know (PLATFORM-067).
const OTHER: &str = "_OTHER";

/// The `Content-Security-Policy` of a response that sets none of its own: what a browser shows of
/// it loads nothing, sets no base address, and no page may frame it (SEC-12).
const CONTENT_POLICY: &str = "default-src 'none'; base-uri 'none'; frame-ancestors 'none'";

/// The security headers on every response, health probes included (SEC-12).
pub(super) fn security_headers(router: Router) -> Router {
    router.layer(
        ServiceBuilder::new()
            // A download, which adds `sandbox`, and development's API reference, which loads its
            // scripts, each set their own.
            .layer(SetResponseHeaderLayer::if_not_present(
                header::CONTENT_SECURITY_POLICY,
                HeaderValue::from_static(CONTENT_POLICY),
            ))
            .layer(SetResponseHeaderLayer::overriding(
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ))
            .layer(SetResponseHeaderLayer::overriding(
                header::REFERRER_POLICY,
                HeaderValue::from_static("no-referrer"),
            ))
            // No response may be kept by a cache: an authenticated one is the caller's alone, and
            // a session's response holds its tokens. A response that a cache may keep sets its own.
            .layer(SetResponseHeaderLayer::if_not_present(
                header::CACHE_CONTROL,
                HeaderValue::from_static("no-store"),
            )),
    )
}

/// What the stack below the security headers takes from the pipeline.
pub(super) struct Stack {
    pub(super) clock: SharedClock,
    pub(super) max_concurrent: usize,
    pub(super) trusted_proxies: TrustedProxies,
    pub(super) origins: Origins,
    pub(super) ip_limit: Arc<IpLimit>,
    pub(super) authenticator: Authenticator,
    pub(super) authorizer: Authorizer,
    // part: files
    /// How many bytes one user's uploads may hold in a day (PLATFORM-093).
    pub(super) upload_bytes: u32,
    // end part: files
}

/// The stack every request below the security headers passes, health probes aside, in the order
/// of architecture §6: trace context, the request log, CORS, panic catching, the client, the
/// concurrency limit, the IP limit, the cross-site check, and the check of a caller that is gone.
pub(super) fn request(router: Router, stack: Stack) -> Router {
    let layers = ServiceBuilder::new()
        .layer(middleware::from_fn(trace))
        .layer(middleware::from_fn_with_state(stack.clock.clone(), log))
        // Outside the catch, so that a listed origin's browser can read a panic's 500 too
        // (PLATFORM-058).
        .layer(middleware::from_fn_with_state(stack.origins.clone(), cors))
        .layer(CatchPanicLayer::custom(panicked))
        .layer(middleware::from_fn_with_state(
            stack.trusted_proxies,
            client,
        ))
        .layer(HandleErrorLayer::new(overloaded))
        .layer(LoadShedLayer::new())
        .layer(GlobalConcurrencyLimitLayer::new(stack.max_concurrent))
        .layer(middleware::from_fn_with_state(stack.ip_limit, ip_limit))
        .layer(middleware::from_fn_with_state(stack.origins, cross_site))
        .layer(Extension(stack.authenticator))
        .layer(Extension(stack.authorizer))
        .layer(middleware::from_fn_with_state(stack.clock, caller_gone));
    // part: files
    let layers = layers.layer(Extension(UploadTurns::new(stack.upload_bytes)));
    // end part: files
    // part: client_telemetry
    let layers = layers.layer(Extension(BatchTurns::new()));
    // end part: client_telemetry
    router.layer(layers)
}

/// The layers of a route group: its timeout and body limit, and the check of its query
/// parameters against its documentation.
pub(super) fn route_group<S>(route: MethodRouter<S>, queries: QueryNames) -> MethodRouter<S>
where
    S: Clone + Send + Sync + 'static,
{
    route.layer(
        ServiceBuilder::new()
            .layer(HandleErrorLayer::new(timed_out))
            .layer(TimeoutLayer::new(GROUP_TIMEOUT))
            .layer(middleware::from_fn(body_limit))
            .layer(middleware::from_fn_with_state(Arc::new(queries), query)),
    )
}

// part: files
/// The layers of an upload route: its timeout, and the check of its query parameters against its
/// documentation. It sets no body limit: the handler reads the body through `Upload`, with the
/// limit its module sets (PLATFORM-074).
pub(super) fn upload_group<S>(route: MethodRouter<S>, queries: QueryNames) -> MethodRouter<S>
where
    S: Clone + Send + Sync + 'static,
{
    route.layer(
        ServiceBuilder::new()
            .layer(HandleErrorLayer::new(timed_out))
            .layer(TimeoutLayer::new(UPLOAD_TIMEOUT))
            .layer(middleware::from_fn_with_state(Arc::new(queries), query)),
    )
}
// end part: files

// part: client_telemetry
/// The layers of a route that takes a batch of telemetry: a route group's timeout, and the check
/// of its query parameters against its documentation. It sets no body limit: the handler reads
/// the body through `Batch`, with the limit its module sets (PLATFORM-090).
pub(super) fn batch_group<S>(route: MethodRouter<S>, queries: QueryNames) -> MethodRouter<S>
where
    S: Clone + Send + Sync + 'static,
{
    route.layer(
        ServiceBuilder::new()
            .layer(HandleErrorLayer::new(timed_out))
            .layer(TimeoutLayer::new(GROUP_TIMEOUT))
            .layer(middleware::from_fn_with_state(Arc::new(queries), query)),
    )
}
// end part: client_telemetry

/// The layers of a route that proving the caller's email address needs: a route group's, and the
/// marker that lets `Principal` prove a caller whose account hasn't proved it (AUTH-025).
pub(super) fn verifying_group<S>(route: MethodRouter<S>, queries: QueryNames) -> MethodRouter<S>
where
    S: Clone + Send + Sync + 'static,
{
    route_group(route, queries).layer(Extension(Verifying))
}

/// The layers of a route that setting up a second factor needs: a route group's, and the marker
/// that lets `Principal` prove a caller whose account has none while the deployment requires one,
/// or hasn't accepted the terms of service in force (AUTH-070, AUTH-106).
pub(super) fn enrolling_group<S>(route: MethodRouter<S>, queries: QueryNames) -> MethodRouter<S>
where
    S: Clone + Send + Sync + 'static,
{
    route_group(route, queries).layer(Extension(Enrolling))
}

/// The layers of a route that reading or accepting the terms of service needs: a route group's,
/// and the marker that lets `Principal` prove a caller whose account hasn't accepted the version
/// in force, or has no second factor while the deployment requires one (AUTH-106, AUTH-070).
pub(super) fn accepting_group<S>(route: MethodRouter<S>, queries: QueryNames) -> MethodRouter<S>
where
    S: Clone + Send + Sync + 'static,
{
    route_group(route, queries).layer(Extension(Accepting))
}

/// The layers of a route that leaving needs: a route group's, and the marker that lets
/// `Principal` prove a caller whose account hasn't accepted the terms of service in force
/// (AUTH-106).
pub(super) fn leaving_group<S>(route: MethodRouter<S>, queries: QueryNames) -> MethodRouter<S>
where
    S: Clone + Send + Sync + 'static,
{
    route_group(route, queries).layer(Extension(Leaving))
}

// part: files
/// The layers of a download route: a route group's, and the marker that lets `Principal` read a
/// signed URL in the request's query (PLATFORM-080).
pub(super) fn download_group<S>(route: MethodRouter<S>, queries: QueryNames) -> MethodRouter<S>
where
    S: Clone + Send + Sync + 'static,
{
    route_group(route, queries).layer(Extension(TakesSignedUrl))
}
// end part: files

/// Opens the request's server span, as the child of a valid inbound `traceparent`, and writes
/// the span's trace context into `server-timing` (PLATFORM-041, API-16).
async fn trace(request: Request, next: Next) -> Response {
    let parent = TraceContextPropagator::new().extract(&Headers(request.headers()));
    let method = method_name(request.method());
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map(|route| route.as_str().to_owned());
    // The conventions name a span of an unknown method after the protocol instead.
    let shown = if method == OTHER { "HTTP" } else { method };
    let name = route
        .as_ref()
        .map_or_else(|| shown.to_owned(), |route| format!("{shown} {route}"));
    let span = tracing::info_span!(
        "request",
        { names::OTEL_NAME } = name,
        { names::OTEL_KIND } = "server",
        { names::OTEL_STATUS_CODE } = Empty,
        { names::HTTP_REQUEST_METHOD } = method,
        { names::HTTP_ROUTE } = route,
        { names::HTTP_RESPONSE_STATUS_CODE } = Empty,
        { names::ERROR_TYPE } = Empty,
        { names::USER_ID } = Empty,
        { names::WORKSPACE_ID } = Empty,
    );
    // An inbound context that isn't valid leaves the span the root of a new trace. Setting the
    // parent fails only if the span isn't one the tracer follows, and then the request goes on
    // without the inbound trace.
    if let Err(error) = span.set_parent(parent) {
        errors::ignore(&error, "trace_parent_not_set");
    }
    let mut response = next.run(request).instrument(span.clone()).await;
    let status = response.status();
    // The bridge to OpenTelemetry records an unsigned value as text, and the conventions define
    // the status as a number, which the collector's sampling compares (OBS-08).
    span.record(names::HTTP_RESPONSE_STATUS_CODE, i64::from(status.as_u16()));
    if status.is_server_error() {
        span.record(names::OTEL_STATUS_CODE, "error");
    }
    if let Some(traceparent) = telemetry::traceparent(&span) {
        // A traceparent holds only hexadecimal digits and dashes, which a header value accepts.
        match HeaderValue::try_from(format!("trace;desc={traceparent}")) {
            Ok(value) => {
                response
                    .headers_mut()
                    .insert(HeaderName::from_static("server-timing"), value);
            }
            Err(error) => errors::ignore(&error, "server_timing_not_set"),
        }
    }
    response
}

/// Marks the response to a panic, whose `ERROR` line the panic hook has written, so the error is
/// logged once (ERR-10, ERR-12).
#[derive(Clone, Copy)]
struct PanicLogged;

/// Writes one `INFO` line when the request completes, and before it the `ERROR` line of a 5xx
/// with its cause chain, unless the 5xx answers a panic, or says that the deployment turned the
/// route's feature off, which is no failure (PLATFORM-044, OPS-04). It records the request's
/// duration, and gives a 5xx's error code, or `_OTHER` for one without, to the metric and the
/// request's span as `error.type` (PLATFORM-067). A request that ends before any response gets
/// its line and its duration from [`Completion`].
async fn log(State(clock): State<SharedClock>, request: Request, next: Next) -> Response {
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map(|route| route.as_str().to_owned());
    let completion = Completion::start(clock, method_name(request.method()), route);
    let mut response = next.run(request).await;
    let status = response.status();
    let panicked = response.extensions_mut().remove::<PanicLogged>().is_some();
    let mut error_type = None;
    if status.is_server_error() {
        let report = response.extensions_mut().remove::<ErrorReport>();
        let code = report.as_ref().map_or(OTHER, |report| report.code);
        Span::current().record(names::ERROR_TYPE, code);
        error_type = Some(code);
        let turned_off = code == RequestError::FeatureDisabled.code();
        if !panicked && !turned_off {
            tracing::error!(
                { names::ERROR_TYPE } = report.as_ref().map(|report| report.code),
                { names::EXCEPTION_MESSAGE } = report.as_ref().map(|report| report.chain.as_str()),
                "request failed"
            );
        }
    }
    completion.write(status, error_type);
    response
}

/// The method as OpenTelemetry's conventions give it: one of RFC 9110's methods, `PATCH` or
/// `QUERY`, or `_OTHER` for any other, so a client can't add values without bound.
fn method_name(method: &Method) -> &'static str {
    match method.as_str() {
        "CONNECT" => "CONNECT",
        "DELETE" => "DELETE",
        "GET" => "GET",
        "HEAD" => "HEAD",
        "OPTIONS" => "OPTIONS",
        "PATCH" => "PATCH",
        "POST" => "POST",
        "PUT" => "PUT",
        "QUERY" => "QUERY",
        "TRACE" => "TRACE",
        _ => OTHER,
    }
}

/// Answers a panic with the 500 problem. The panic hook has already logged it, with its
/// message and location (ERR-12).
fn panicked(_payload: Box<dyn Any + Send + 'static>) -> Response {
    let mut response = Problem(RequestError::Panicked).into_response();
    response.extensions_mut().insert(PanicLogged);
    response
}

/// Answers a request that load shedding refused with the 503 problem and `Retry-After`
/// (PLATFORM-039).
async fn overloaded(error: BoxError) -> Response {
    if error.is::<tower::load_shed::error::Overloaded>() {
        Problem(RequestError::Overloaded).into_response()
    } else {
        Problem(Internal::new(error)).into_response()
    }
}

/// Answers a request past its route group's timeout with the 503 problem and `Retry-After`
/// (PLATFORM-042).
async fn timed_out(error: BoxError) -> Response {
    if error.is::<tower::timeout::error::Elapsed>() {
        Problem(RequestError::TimedOut).into_response()
    } else {
        Problem(Internal::new(error)).into_response()
    }
}

/// Refuses a body whose declared length is over the route group's limit before reading it
/// (PLATFORM-048), and limits what an extractor reads of any other body (PLATFORM-050).
async fn body_limit(request: Request, next: Next) -> Response {
    let declared = request.headers().get(header::CONTENT_LENGTH).map(|length| {
        length
            .to_str()
            .ok()
            .and_then(|length| length.parse::<usize>().ok())
    });
    // A length that isn't a number Rust can hold is over any limit.
    if declared.is_some_and(|length| length.is_none_or(|length| length > GROUP_BODY_LIMIT)) {
        return Problem(RequestError::PayloadTooLarge).into_response();
    }
    let request = request.map(|body| Body::new(Limited::new(body, GROUP_BODY_LIMIT)));
    next.run(request).await
}

/// Refuses query parameters that the route's documentation doesn't list (PLATFORM-045). `HEAD`
/// takes the parameters of the `GET` that serves it, and a method the route doesn't serve
/// passes, so the router answers it with 405.
async fn query(State(queries): State<Arc<QueryNames>>, request: Request, next: Next) -> Response {
    if let (Some(allowed), Some(query)) = (queries.get(request.method()), request.uri().query()) {
        let mut unknown: Vec<String> = url::form_urlencoded::parse(query.as_bytes())
            .map(|(name, _)| name.into_owned())
            .filter(|name| !allowed.contains(name))
            .collect();
        unknown.sort();
        unknown.dedup();
        if !unknown.is_empty() {
            let errors = unknown
                .iter()
                .map(|name| {
                    FieldError::new(
                        parameter_pointer(name),
                        "unknown",
                        "The route takes no query parameter of this name.",
                    )
                })
                .collect();
            return Problem(RequestError::InvalidQuery(errors)).into_response();
        }
    }
    next.run(request).await
}

/// The request's headers, as the trace context propagator reads them.
struct Headers<'a>(&'a HeaderMap);

impl Extractor for Headers<'_> {
    fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).and_then(|value| value.to_str().ok())
    }

    fn keys(&self) -> Vec<&str> {
        self.0.keys().map(HeaderName::as_str).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_067_each_method_http_defines_is_named_and_any_other_is_other() {
        for defined in [
            "CONNECT", "DELETE", "GET", "HEAD", "OPTIONS", "PATCH", "POST", "PUT", "QUERY", "TRACE",
        ] {
            let method = Method::from_bytes(defined.as_bytes()).unwrap();
            assert_eq!(method_name(&method), defined);
        }
        for other in ["PROPFIND", "get", "PURGE"] {
            let method = Method::from_bytes(other.as_bytes()).unwrap();
            assert_eq!(method_name(&method), OTHER, "{other}");
        }
    }
}
