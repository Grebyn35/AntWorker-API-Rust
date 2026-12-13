//! What the OpenAPI document says of the API as a whole, beyond each route's own annotations: the
//! credentials that authenticate a request (AUTH-009), the trace context that a request may name
//! and that each response gives (PLATFORM-041, API-16), the `Date` of each response
//! (PLATFORM-115), and, in its `info`, what a later release of `/v1` may add (API-17, API-18).

use utoipa::openapi::{
    Components, ObjectBuilder, OpenApi, RefOr, Required, Response, Type,
    path::{Operation, ParameterBuilder, ParameterIn},
    security::{
        ApiKey, ApiKeyValue, HttpAuthScheme, HttpBuilder, SecurityRequirement, SecurityScheme,
    },
};

use super::{super::Access, header};
use crate::authn::ACCESS_COOKIE;
// part: files
use crate::signed_urls::SIGNATURE;
// end part: files

/// The security scheme of an access token in the `Authorization` header (AUTH-009).
const BEARER: &str = "access_token";

/// The security scheme of a browser's access cookie (AUTH-009, AUTH-015).
const COOKIE: &str = "access_cookie";

// part: files
/// The security scheme of a signed URL, which a download that takes one takes in place of a
/// credential (PLATFORM-080).
const SIGNED_URL: &str = "signed_url";
// end part: files

/// The header of a request's trace context (PLATFORM-041).
const TRACEPARENT: &str = "traceparent";

/// The header of a response's trace context (API-16).
const SERVER_TIMING: &str = "server-timing";

/// The header of the time at which the API answered (PLATFORM-115).
const DATE: &str = "date";

/// The description of the document, in its `info`: what a later release of `/v1` may add, and
/// what a client does with each kind of addition (API-18), and what a fork that leaves out a part
/// of the template leaves out (SYSTEM-001).
const DESCRIPTION: &str = "\
The HTTP contract of the API's `/v1`.

A later release of `/v1` only adds to it (API-18): operations, optional fields of a request, \
fields of an answer, a request taken where it was refused, a permission's name, and an \
alternative of an answer that lists its alternatives: a frame type of the stream's catalog \
`Frame`, an action of the audit log's catalog `AuditEntry`, and an error code of an operation. \
A client passes over a field of an answer, a frame, an entry of a log and a permission's name \
that it doesn't know (API-05, ADR-0214, ADR-0230), and answers an error code that it doesn't \
know as its status says (API-04). Anything else changes only with `/v2`, a new value of a \
closed set that an answer holds among them, such as a member's `role`.

A fork that leaves out one of the template's parts leaves out what the part holds: its \
operations, its frames, its actions, its permissions, its member of the capabilities' \
`features`, whose absence tells a client that the API lacks the part (SYSTEM-001), and the \
fields that it adds to the answers of the rest, which no schema requires, and which an answer \
leaves out where it has none (ADR-0281).";

/// Adds to `document`'s components the security schemes that its operations name, and gives its
/// `info` the document's description.
pub(super) fn describe(document: &mut OpenApi) {
    document.info.description = Some(DESCRIPTION.to_owned());
    let components = document.components.get_or_insert_with(Components::new);
    let schemes = [
        (
            BEARER,
            SecurityScheme::Http(
                HttpBuilder::new()
                    .scheme(HttpAuthScheme::Bearer)
                    .description(Some(
                        "The session's access token, as `Authorization: Bearer <token>`, which \
                         an answer that gives the session new tokens holds where its request \
                         carried no `Origin` (AUTH-015). An expired one answers 401 \
                         `request.access_token_expired`, and a client refreshes its session \
                         (AUTH-009, AUTH-010).",
                    ))
                    .build(),
            ),
        ),
        (
            COOKIE,
            SecurityScheme::ApiKey(ApiKey::Cookie(ApiKeyValue::with_description(
                format!("__Host-{ACCESS_COOKIE}"),
                "A browser's access token: the cookie that an answer that gives the session new \
                 tokens sets where its request carried `Origin`, as a browser's does (AUTH-015). It \
                 authenticates a request that carries no `Authorization` header (AUTH-009)."
                    .to_owned(),
            ))),
        ),
        // part: files
        (
            SIGNED_URL,
            SecurityScheme::ApiKey(ApiKey::Query(ApiKeyValue::with_description(
                SIGNATURE,
                "The signature of a signed URL that the API gave, which, with the URL's \
                 `expires` and `session`, authenticates a download that takes one in place of \
                 an access token (PLATFORM-080).",
            ))),
        ),
        // end part: files
    ];
    for (name, scheme) in schemes {
        components
            .security_schemes
            .insert(name.to_owned(), RefOr::T(scheme));
    }
}

/// Documents on `operation`, served at `access`, the credentials that authenticate it, the
/// `traceparent` that it takes, and the `server-timing` and the `Date` of each of its responses.
pub(super) fn operation(operation: &mut Operation, access: Access) {
    if !matches!(access, Access::Public) {
        let security = [requirement(BEARER), requirement(COOKIE)]
            .into_iter()
            // part: files
            .chain(
                super::query_names(operation)
                    .contains(SIGNATURE)
                    .then(|| requirement(SIGNED_URL)),
            )
            // end part: files
            .collect();
        operation.security = Some(security);
    }
    operation.parameters.get_or_insert_default().push(
        ParameterBuilder::new()
            .name(TRACEPARENT)
            .parameter_in(ParameterIn::Header)
            .required(Required::False)
            .schema(Some(ObjectBuilder::new().schema_type(Type::String)))
            .description(Some(
                "A W3C Trace Context `traceparent`. A valid one makes the request's trace \
                     continue its trace, so the trace ID of the answer's `server-timing` is its \
                     own, and its flags change nothing of what the API records: the API samples \
                     the request's trace whatever they say, and the flags of the answer's \
                     `server-timing` are `01`. The request of one that isn't valid starts a trace \
                     of its own (PLATFORM-041).",
            ))
            .build()
            .into(),
    );
    for response in operation.responses.responses.values_mut() {
        if let RefOr::T(response) = response {
            every_response(response);
        }
    }
}

/// Documents on `response` its `server-timing`, which the outermost layer of the stack writes on
/// every response that the router answers (API-16), and its `Date`, which the HTTP server writes
/// on every response (PLATFORM-115).
pub(super) fn every_response(response: &mut Response) {
    response.headers.insert(
        DATE.to_owned(),
        header(
            "When the API answered, to the second, by its host's time of day (RFC 9110). A \
             client counts the \
             time left until a timestamp of the answer from it, such as a session's \
             `access_token_expires_at`, rather than from its own clock (PLATFORM-115).",
        )
        .into(),
    );
    response.headers.insert(
        SERVER_TIMING.to_owned(),
        header(
            "The request's trace context, as `trace;desc=<traceparent>`, whose trace ID a \
             problem's `trace_id` gives too, as do the frames of the events that the request \
             published, on its caller's streams (API-16, REALTIME-002).",
        )
        .into(),
    );
}

/// The requirement of the security scheme `name` alone.
fn requirement(name: &str) -> SecurityRequirement {
    SecurityRequirement::new::<&str, [&str; 0], &str>(name, [])
}
