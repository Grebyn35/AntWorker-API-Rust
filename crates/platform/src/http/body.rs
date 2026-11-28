//! Request bodies: the JSON extractor (PLATFORM-049, PLATFORM-050), that of a JSON Merge Patch
//! (API-03), with the idempotency key of a keyed route (PLATFORM-037), and the collection of every
//! field that a request type's conversion into domain types refuses (PLATFORM-051, API-10).

use axum::{
    body::Bytes,
    extract::{FromRequest, Request},
    http::header,
};
use http_body_util::{BodyExt, LengthLimitError};
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};

use super::docs::IDEMPOTENCY_KEY;
use crate::{
    errors::{BodyFault, FieldError, Problem, RequestError},
    idempotency::IdempotencyKey,
    types::Invalid,
};

/// A JSON body, parsed into `T`. `T` declares `#[serde(deny_unknown_fields)]`, so a field it
/// doesn't take is refused (API-08).
#[derive(Debug)]
pub struct Json<T>(pub T);

impl<T, S> FromRequest<S> for Json<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = Problem<RequestError>;

    async fn from_request(request: Request, _: &S) -> Result<Self, Self::Rejection> {
        let bytes = read(request, JSON).await?;
        parse(&bytes).map(Self)
    }
}

/// A `PATCH` route's body, a JSON Merge Patch (RFC 7396) sent as `application/merge-patch+json`
/// (API-03), parsed into `T` as [`Json`] parses its body. `T` holds the members a patch may
/// change: one it makes optional is left as it is when the patch doesn't name it, and it may
/// require one while that is the resource's only editable member (ADR-0088).
#[derive(Debug)]
pub struct MergePatch<T>(pub T);

impl<T, S> FromRequest<S> for MergePatch<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = Problem<RequestError>;

    async fn from_request(request: Request, _: &S) -> Result<Self, Self::Rejection> {
        let bytes = read(request, MERGE_PATCH).await?;
        parse(&bytes).map(Self)
    }
}

/// The media type of a JSON body.
const JSON: &str = "application/json";

/// The media type of a JSON Merge Patch (RFC 7396).
const MERGE_PATCH: &str = "application/merge-patch+json";

/// The JSON body of a route that accepts an `Idempotency-Key` (API-12), and the request's key, if
/// it sent one, with the fingerprint of its method, path, query and body (PLATFORM-036).
#[derive(Debug)]
pub struct Idempotent<T> {
    /// The body, parsed as [`Json`] parses it.
    pub body: T,
    /// The key, which the operation's unit of work claims.
    pub key: Option<IdempotencyKey>,
}

impl<T, S> FromRequest<S> for Idempotent<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = Problem<RequestError>;

    async fn from_request(request: Request, _: &S) -> Result<Self, Self::Rejection> {
        let method = request.method().as_str().to_owned();
        let path = request.uri().path().to_owned();
        let query = request.uri().query().unwrap_or_default().to_owned();
        let header = request.headers().get(IDEMPOTENCY_KEY).cloned();
        // A key that isn't one is refused before the body is read (API-10).
        if header
            .as_ref()
            .is_some_and(|value| !IdempotencyKey::is_key(value.as_bytes()))
        {
            return Err(Problem(RequestError::InvalidIdempotencyKey));
        }
        let bytes = read(request, JSON).await?;
        let digest: [u8; 32] = Sha256::digest(&bytes).into();
        let key = header
            .map(|value| {
                IdempotencyKey::parse(value.as_bytes(), &method, &path, &query, b"", &digest)
                    .ok_or(Problem(RequestError::InvalidIdempotencyKey))
            })
            .transpose()?;
        Ok(Self {
            body: parse(&bytes)?,
            key,
        })
    }
}

/// The body of `request`, which must be sent as `media_type`, read up to its route's limit
/// (PLATFORM-049, PLATFORM-050).
async fn read(request: Request, media_type: &'static str) -> Result<Bytes, Problem<RequestError>> {
    if !is_media_type(request.headers().get(header::CONTENT_TYPE), media_type) {
        return Err(Problem(RequestError::InvalidBody(BodyFault::ContentType(
            media_type,
        ))));
    }
    match request.into_body().collect().await {
        Ok(collected) => Ok(collected.to_bytes()),
        Err(error) if is_too_large(&error) => Err(Problem(RequestError::PayloadTooLarge)),
        Err(_) => Err(Problem(RequestError::InvalidBody(BodyFault::Incomplete))),
    }
}

/// `bytes`, one JSON value with nothing but white space after it, parsed into `T`, or the field
/// the parser failed at (PLATFORM-049).
fn parse<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, Problem<RequestError>> {
    let deserializer = &mut serde_json::Deserializer::from_slice(bytes);
    let value = serde_path_to_error::deserialize(&mut *deserializer).map_err(|error| {
        let fault = if error.inner().is_data() {
            BodyFault::Shape(pointer(error.path()))
        } else {
            BodyFault::Syntax
        };
        Problem(RequestError::InvalidBody(fault))
    })?;
    deserializer
        .end()
        .map_err(|_| Problem(RequestError::InvalidBody(BodyFault::Syntax)))?;
    Ok(value)
}

/// Whether a `Content-Type` is `media_type`, with no parameter but a `charset` of `utf-8`.
pub(super) fn is_media_type(value: Option<&axum::http::HeaderValue>, media_type: &str) -> bool {
    let Some(value) = value.and_then(|value| value.to_str().ok()) else {
        return false;
    };
    let mut parts = value.split(';').map(str::trim);
    let media_type_ok = parts
        .next()
        .is_some_and(|sent| sent.eq_ignore_ascii_case(media_type));
    media_type_ok
        && parts.all(|parameter| {
            parameter.split_once('=').is_some_and(|(name, value)| {
                name.trim().eq_ignore_ascii_case("charset")
                    && value.trim().trim_matches('"').eq_ignore_ascii_case("utf-8")
            })
        })
}

/// Whether `error`, or an error it comes from, is a body's growing past its limit.
pub(super) fn is_too_large(error: &(dyn std::error::Error + 'static)) -> bool {
    let mut current = Some(error);
    while let Some(error) = current {
        if error.is::<LengthLimitError>() {
            return true;
        }
        current = error.source();
    }
    false
}

/// The JSON Pointer of the field a parser failed at, or `None` when it failed at the body's top.
fn pointer(path: &serde_path_to_error::Path) -> Option<String> {
    let segments: Vec<String> = path
        .iter()
        .filter_map(|segment| match segment {
            serde_path_to_error::Segment::Seq { index } => Some(index.to_string()),
            serde_path_to_error::Segment::Map { key } => Some(escape(key)),
            serde_path_to_error::Segment::Enum { variant } => Some(escape(variant)),
            serde_path_to_error::Segment::Unknown => None,
        })
        .collect();
    (!segments.is_empty()).then(|| format!("/{}", segments.join("/")))
}

/// A segment of a JSON Pointer, with `~` and `/` escaped (RFC 6901).
fn escape(segment: &str) -> String {
    segment.replace('~', "~0").replace('/', "~1")
}

/// Every field a request type's conversion into domain types refused, so one response names them
/// all (API-10).
#[derive(Debug, Default)]
pub struct FieldErrors(Vec<FieldError>);

impl FieldErrors {
    /// No refused field yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// The value of the field at the JSON Pointer `field`, or `None`, recording why, when its
    /// domain type refused it.
    pub fn check<T>(&mut self, field: &str, result: Result<T, Invalid>) -> Option<T> {
        result
            .map_err(|invalid| {
                self.0
                    .push(FieldError::new(field, invalid.code, invalid.message));
            })
            .ok()
    }

    /// `value`, which the checked fields built, unless a field was refused: then the 400
    /// `request.invalid_fields` that names every refused field (PLATFORM-051).
    pub fn finish<T>(self, value: Option<T>) -> Result<T, RequestError> {
        match value {
            Some(value) if self.0.is_empty() => Ok(value),
            _ => Err(RequestError::InvalidFields(self.0)),
        }
    }

    /// `value`, which the checked query parameters built, unless one was refused: then the 400
    /// `request.invalid_query` that names every refused parameter (PLATFORM-045).
    pub fn finish_query<T>(self, value: Option<T>) -> Result<T, RequestError> {
        match value {
            Some(value) if self.0.is_empty() => Ok(value),
            _ => Err(RequestError::InvalidQuery(self.0)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether a request sent with `content_type` sends `media_type`.
    fn sent(content_type: Option<&'static str>, media_type: &str) -> bool {
        let header = content_type.map(axum::http::HeaderValue::from_static);
        is_media_type(header.as_ref(), media_type)
    }

    #[test]
    fn platform_049_a_body_must_be_sent_as_json() {
        assert!(sent(Some("application/json"), JSON));
        assert!(sent(Some("Application/JSON; charset=UTF-8"), JSON));
        assert!(!sent(None, JSON));
        assert!(!sent(Some("text/plain"), JSON));
        assert!(!sent(Some("application/json; charset=latin1"), JSON));
        assert!(!sent(Some("application/json-patch+json"), JSON));
        assert!(!sent(Some("application/merge-patch+json"), JSON));
    }

    #[test]
    fn platform_049_a_merge_patch_must_be_sent_as_one() {
        assert!(sent(Some("application/merge-patch+json"), MERGE_PATCH));
        assert!(sent(
            Some("application/merge-patch+json; charset=utf-8"),
            MERGE_PATCH
        ));
        assert!(!sent(Some("application/json"), MERGE_PATCH));
        assert!(!sent(Some("application/json-patch+json"), MERGE_PATCH));
    }

    #[test]
    fn platform_051_every_refused_field_is_named() {
        let mut errors = FieldErrors::new();
        let first = errors.check("/a", Err::<u8, _>(Invalid::new("too_long", "Too long.")));
        let second = errors.check("/b", Ok::<_, Invalid>(2));
        let third = errors.check("/c/0", Err::<u8, _>(Invalid::new("required", "Required.")));
        let error = errors.finish(first.zip(second).zip(third)).unwrap_err();
        let RequestError::InvalidFields(fields) = error else {
            unreachable!("{error:?}");
        };
        let named: Vec<(&str, &str)> = fields
            .iter()
            .map(|field| (field.field.as_str(), field.code))
            .collect();
        assert_eq!(named, [("/a", "too_long"), ("/c/0", "required")]);
    }

    #[test]
    fn platform_051_a_refused_field_refuses_the_request_whatever_the_others_built() {
        let mut errors = FieldErrors::new();
        let refused = errors.check("/a", Err::<u8, _>(Invalid::new("too_long", "Too long.")));
        assert!(refused.is_none());

        // A value built from the fields that weren't refused.
        let error = errors.finish(Some(2)).unwrap_err();

        let RequestError::InvalidFields(fields) = error else {
            unreachable!("{error:?}");
        };
        assert_eq!(fields.len(), 1);
        assert_eq!(fields[0].field, "/a");
    }

    #[test]
    fn platform_045_a_refused_parameter_refuses_the_query_whatever_the_others_built() {
        let mut errors = FieldErrors::new();
        let refused = errors.check(
            "/limit",
            Err::<u8, _>(Invalid::new("out_of_range", "Over.")),
        );
        assert!(refused.is_none());

        let error = errors.finish_query(Some(2)).unwrap_err();

        let RequestError::InvalidQuery(parameters) = error else {
            unreachable!("{error:?}");
        };
        assert_eq!(parameters.len(), 1);
        assert_eq!(parameters[0].field, "/limit");
    }

    #[tokio::test]
    async fn platform_049_a_body_whose_reading_fails_but_for_its_limit_is_an_invalid_body() {
        let request = |body: axum::body::Body| {
            Request::builder()
                .method("POST")
                .uri("/v1/things")
                .header(header::CONTENT_TYPE, JSON)
                .body(body)
                .unwrap()
        };
        // The sender closes the connection in the middle of the body.
        let cut = axum::body::Body::from_stream(futures_util::stream::iter([
            Ok(Bytes::from_static(br#"{"name":"#)),
            Err(std::io::Error::from(std::io::ErrorKind::ConnectionReset)),
        ]));
        let over = axum::body::Body::new(http_body_util::Limited::new(
            axum::body::Body::from(r#"{"name":"Ada"}"#),
            4,
        ));

        let stopped = Json::<serde_json::Value>::from_request(request(cut), &()).await;
        let limited = Json::<serde_json::Value>::from_request(request(over), &()).await;

        assert!(
            matches!(
                stopped,
                Err(Problem(RequestError::InvalidBody(BodyFault::Incomplete)))
            ),
            "{stopped:?}"
        );
        assert!(
            matches!(limited, Err(Problem(RequestError::PayloadTooLarge))),
            "{limited:?}"
        );
    }

    #[test]
    fn platform_049_bytes_after_the_body_s_json_value_make_it_no_json() {
        let parsed = |body: &str| parse::<serde_json::Value>(body.as_bytes());

        for body in [
            r#"{"name":"Ada"}garbage"#,
            r#"{"name":"Ada"}{"name":"Grace"}"#,
            "{} 7",
        ] {
            let fault = parsed(body).map_err(|Problem(error)| error);
            assert!(
                matches!(fault, Err(RequestError::InvalidBody(BodyFault::Syntax))),
                "{body}: {fault:?}"
            );
        }
        assert!(parsed(" {\"name\":\"Ada\"}\r\n\t ").is_ok());
    }

    #[tokio::test]
    async fn platform_049_each_json_extractor_refuses_bytes_after_the_body_s_json_value() {
        let request = |media_type: &'static str| {
            Request::builder()
                .method("POST")
                .uri("/v1/things")
                .header(header::CONTENT_TYPE, media_type)
                .body(axum::body::Body::from(r#"{"name":"Ada"}garbage"#))
                .unwrap()
        };
        type Value = serde_json::Value;

        let faults = [
            Json::<Value>::from_request(request(JSON), &()).await.err(),
            MergePatch::<Value>::from_request(request(MERGE_PATCH), &())
                .await
                .err(),
            Idempotent::<Value>::from_request(request(JSON), &())
                .await
                .err(),
        ];

        for fault in faults {
            assert!(
                matches!(
                    fault,
                    Some(Problem(RequestError::InvalidBody(BodyFault::Syntax)))
                ),
                "{fault:?}"
            );
        }
    }

    #[tokio::test]
    async fn api_10_a_keyed_body_refuses_a_key_that_is_not_one_before_the_body() {
        let request = Request::builder()
            .method("POST")
            .uri("/v1/things")
            .header(header::CONTENT_TYPE, "text/plain")
            .header(IDEMPOTENCY_KEY, "not a key")
            .body(axum::body::Body::from("{}"))
            .unwrap();

        let refused = Idempotent::<serde_json::Value>::from_request(request, &()).await;

        assert!(
            matches!(refused, Err(Problem(RequestError::InvalidIdempotencyKey))),
            "{refused:?}"
        );
    }

    #[test]
    fn platform_049_a_pointer_escapes_its_segments() {
        assert_eq!(escape("a/b~c"), "a~1b~0c");
    }
}
