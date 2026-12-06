//! `check-openapi`: the committed `openapi.json` follows the rules for the HTTP contract. Each
//! operation's scope, method and statuses are in `operations`, the shape of lists and their
//! `search` in `lists`, the fields that a response always holds in `presence`, the formats and the
//! properties' names in `schemas`, the bounds of a request body's strings and of its lists in
//! `lengths`, headers' schemas in `headers`, the forms of the document that the check doesn't
//! read in `forms`, the event catalog in `events`, the action catalog in `actions`, the codes that
//! no route lists in `codes`, and the names the document keys its operations and schemas by in
//! `names`, each with the rules it reads, the schema names it reads in the code in
//! `schema_names`, and what the document breaks of the last final release's in `breaking`. This
//! file reads the paths' shape, each operation's access level and responses' descriptions, the
//! codes of the error responses, and the references.

pub mod actions;
mod breaking;
mod codes;
pub mod events;
mod forms;
mod headers;
mod lengths;
mod lists;
pub mod names;
mod operations;
mod presence;
mod schema_names;
mod schemas;

use serde_json::{Map, Value};

use crate::{Finding, Outcome, repo::Repo, text::line_of};

/// The committed document.
const DOCUMENT: &str = "openapi.json";

/// The access levels of API-14.
const ACCESS_LEVELS: [&str; 3] = ["public", "user", "workspace"];

/// The one code that a public route answers 403 with: a change from an origin that the API
/// doesn't list (ERR-03, PLATFORM-059).
const ORIGIN_NOT_ALLOWED: &str = "request.origin_not_allowed";

/// The keys of a path item that hold operations.
const METHODS: [&str; 8] = [
    "get", "put", "post", "delete", "options", "head", "patch", "trace",
];

/// Checks the committed document, and what it breaks of the last final release's (`breaking`).
pub fn check_against_release(repo: &Repo) -> Outcome {
    let mut outcome = check(repo);
    let (report, broken) = breaking::check(repo);
    outcome.report.extend(report);
    outcome.findings.extend(broken);
    outcome
}

/// Checks the committed document.
pub fn check(repo: &Repo) -> Outcome {
    let Some(file) = repo.file(DOCUMENT) else {
        return Outcome {
            report: Vec::new(),
            findings: vec![Finding::new(
                DOCUMENT,
                1,
                "the document is missing (API-17)",
            )],
        };
    };
    let document: Value = match serde_json::from_str(&file.text) {
        Ok(document) => document,
        Err(error) => {
            return Outcome {
                report: Vec::new(),
                findings: vec![Finding::new(DOCUMENT, error.line(), error.to_string())],
            };
        }
    };
    let located = |problems: Vec<Problem>| -> Vec<Finding> {
        problems
            .into_iter()
            .map(|(needle, message)| Finding::new(DOCUMENT, line_of(&file.text, &needle), message))
            .collect()
    };
    let unread = forms::check(&document);
    if !unread.is_empty() {
        return Outcome {
            report: Vec::new(),
            findings: located(unread),
        };
    }
    let mut problems = Vec::new();
    let empty = Map::new();
    let paths = document["paths"].as_object().unwrap_or(&empty);
    for (path, item) in paths {
        problems.extend(path_shape(path));
        for method in METHODS {
            if let Some(operation) = item.get(method) {
                problems.extend(operation_problems(path, method, operation));
            }
        }
    }
    problems.extend(references(&document, &document));
    problems.extend(operations::check(&document));
    problems.extend(lists::check(&document));
    problems.extend(presence::check(&document));
    problems.extend(schemas::problems(&document));
    problems.extend(names::operation_ids(&document));
    let code = names::code(repo);
    problems.extend(names::unread(&code.schemas, &document));
    components(&document, &mut problems);
    let mut findings = located(problems);
    findings.extend(events::check(repo, &document));
    findings.extend(actions::check(repo, &document));
    findings.extend(codes::check(repo, &document));
    findings.extend(names::findings(code, &document));
    Outcome {
        report: Vec::new(),
        findings,
    }
}

/// API-17 and ERR-13: of `document`'s components, each response has a description and lists its
/// codes.
fn components(document: &Value, problems: &mut Vec<Problem>) {
    let empty = Map::new();
    let responses = document["components"]["responses"]
        .as_object()
        .unwrap_or(&empty);
    for (name, response) in responses {
        let here = format!("the response {name}");
        let description = response["description"].as_str().unwrap_or_default();
        if description.trim().is_empty() {
            problems.push((
                quoted(name),
                format!("{here} has no description, which OpenAPI requires (API-17)"),
            ));
        }
        problems.extend(error_codes(
            &here,
            &quoted(name),
            name,
            response,
            description,
        ));
    }
}

/// A problem, with the text to find its line by.
type Problem = (String, String);

/// API-01: a path is under `/v1`, its segments are lowercase kebab-case, and its parameters are
/// named `{<resource>_id}`.
fn path_shape(path: &str) -> Vec<Problem> {
    let mut problems = Vec::new();
    let Some(rest) = path.strip_prefix("/v1/") else {
        return vec![(quoted(path), format!("{path} isn't under /v1 (API-01)"))];
    };
    for segment in rest.split('/') {
        let fine = if let Some(name) = segment.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
            name.ends_with("_id") && is_snake_case(name)
        } else {
            !segment.is_empty()
                && segment.split('-').all(|word| {
                    !word.is_empty()
                        && word
                            .chars()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                })
        };
        if !fine {
            problems.push((
                quoted(path),
                format!("{path}: the segment {segment} isn't kebab-case or a {{<resource>_id}} parameter (API-01)"),
            ));
        }
    }
    problems
}

/// API-17, ERR-02 and ERR-13: the operation states its access level, every response has a
/// description, and every error response lists its codes.
fn operation_problems(path: &str, method: &str, operation: &Value) -> Vec<Problem> {
    let mut problems = Vec::new();
    let here = format!("{} {path}", method.to_ascii_uppercase());
    let needle = quoted(path);
    match operation["x-access"].as_str() {
        // part: superadmins
        Some("superadmin") => {}
        // end part: superadmins
        Some(access) if ACCESS_LEVELS.contains(&access) => {}
        _ => problems.push((
            needle.clone(),
            format!("{here} doesn't state its access level in x-access (API-17)"),
        )),
    }
    let empty = Map::new();
    for (status, response) in operation["responses"].as_object().unwrap_or(&empty) {
        let description = response["description"].as_str().unwrap_or_default();
        if description.trim().is_empty() {
            problems.push((
                needle.clone(),
                format!(
                    "{here} answers {status} with no description, which OpenAPI requires (API-17)"
                ),
            ));
        }
        if status.starts_with('4') || status.starts_with('5') {
            problems.extend(error_codes(&here, &needle, status, response, description));
        }
        if status == "403" && operation["x-access"] == "public" {
            problems.extend(
                listed_codes(response)
                    .into_iter()
                    .filter(|code| *code != ORIGIN_NOT_ALLOWED)
                    .map(|code| {
                        (
                            needle.clone(),
                            format!(
                                "{here} is public, and lists the 403 {code}: a caller without a \
                                 credential gets a 401, and a 403 only for its origin (ERR-03)"
                            ),
                        )
                    }),
            );
        }
    }
    problems
}

/// The codes that an error response lists, in the order it lists them.
fn listed_codes(response: &Value) -> Vec<&str> {
    response["content"]["application/problem+json"]["schema"]["allOf"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|part| part["properties"]["code"]["enum"].as_array())
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

/// ERR-02 and ERR-13: an error response is a problem that lists its codes, each once and named
/// `<namespace>.<snake_case_name>`, and its description holds each code between backticks.
fn error_codes(
    here: &str,
    needle: &str,
    status: &str,
    response: &Value,
    description: &str,
) -> Vec<Problem> {
    let codes = listed_codes(response);
    if codes.is_empty() {
        return vec![(
            needle.to_owned(),
            format!("{here} answers {status} without a problem that lists its codes (ERR-13)"),
        )];
    }
    let mut problems = Vec::new();
    for (index, code) in codes.iter().enumerate() {
        if codes[..index].contains(code) {
            problems.push((
                needle.to_owned(),
                format!("{here}: the {status} response lists the code {code} twice (ERR-13)"),
            ));
            continue;
        }
        let named = code
            .split_once('.')
            .is_some_and(|(namespace, name)| is_snake_case(namespace) && is_snake_case(name));
        if !named {
            problems.push((
                needle.to_owned(),
                format!("{here}: the code {code} isn't <namespace>.<snake_case_name> (ERR-02)"),
            ));
        }
        if !description.contains(&format!("`{code}`")) {
            problems.push((
                needle.to_owned(),
                format!(
                    "{here}: the {status} response's description doesn't hold {code} between \
                     backticks (ERR-13)"
                ),
            ));
        }
    }
    problems
}

/// API-17: every `$ref` in `value` points at something inside `document`, so a route can't
/// document a body with a schema the document doesn't hold.
fn references(document: &Value, value: &Value) -> Vec<Problem> {
    match value {
        Value::Object(members) => members
            .iter()
            .flat_map(|(key, member)| match (key.as_str(), member) {
                ("$ref", Value::String(target)) => {
                    let resolves = target
                        .strip_prefix('#')
                        .is_some_and(|pointer| document.pointer(pointer).is_some());
                    if resolves {
                        Vec::new()
                    } else {
                        vec![(
                            quoted(target),
                            format!("the reference {target} doesn't resolve (API-17)"),
                        )]
                    }
                }
                _ => references(document, member),
            })
            .collect(),
        Value::Array(items) => items
            .iter()
            .flat_map(|item| references(document, item))
            .collect(),
        _ => Vec::new(),
    }
}

fn is_snake_case(name: &str) -> bool {
    !name.is_empty()
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.split('_').all(|word| {
            !word.is_empty()
                && word
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

fn quoted(text: &str) -> String {
    format!("\"{text}\"")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn findings(document: &Value) -> Vec<String> {
        // A type of `app` for each component, whose schema name the check reads.
        let types: String = document["components"]["schemas"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(name, _)| format!("#[derive(ToSchema)]\nstruct {name};\n"))
            .collect();
        let repo = Repo::of(&[
            (DOCUMENT, &document.to_string()),
            ("crates/app/src/types.rs", &types),
        ]);
        check(&repo)
            .findings
            .into_iter()
            .map(|finding| finding.message)
            .collect()
    }

    /// A document with one `GET` at `path`, and `schemas` beside the `Problem` that every
    /// error response refers to.
    fn document(path: &str, operation: Value, mut schemas: Value) -> Value {
        schemas["Problem"] = json!({ "type": "object" });
        json!({
            "openapi": "3.1.0",
            "paths": { path: { "get": operation } },
            "components": { "schemas": schemas },
        })
    }

    fn operation() -> Value {
        json!({
            "x-access": "public",
            "responses": {
                "200": {
                    "description": "The thing.",
                    "content": { "application/json": { "schema": {} } },
                },
                "503": {
                    "description": "`request.timed_out`: Request timed out.",
                    "content": { "application/problem+json": { "schema": { "allOf": [
                        { "$ref": "#/components/schemas/Problem" },
                        { "properties": { "code": { "enum": ["request.timed_out"] } } },
                    ] } } },
                },
            },
        })
    }

    #[test]
    fn api_17_a_document_that_follows_the_rules_passes() {
        let mut get = operation();
        get["parameters"] = json!([{
            "name": "data_export_id", "in": "path", "schema": { "type": "string", "format": "uuid" },
        }]);
        let ok = document(
            "/v1/data-exports/{data_export_id}",
            get,
            json!({ "Export": { "properties": { "created_at": {
                "type": "string", "format": "date-time",
            } } } }),
        );
        assert_eq!(findings(&ok), Vec::<String>::new());
    }

    #[test]
    fn api_17_the_code_s_schema_names_and_the_components_are_checked_both_ways() {
        let document = document("/v1/things", operation(), json!({}));
        let repo = Repo::of(&[
            (DOCUMENT, &document.to_string()),
            (
                "crates/app/src/types.rs",
                "#[derive(ToSchema)]\nstruct Gone;\n",
            ),
        ]);

        let found: Vec<String> = check(&repo)
            .findings
            .into_iter()
            .map(|finding| format!("{}:{}", finding.path, finding.line))
            .collect();

        // `Problem`, a component whose name no code gives, and `Gone`, a name of `app`'s that no
        // component holds.
        assert_eq!(found, ["openapi.json:1", "crates/app/src/types.rs:2"]);
    }

    #[test]
    fn api_01_paths_are_versioned_kebab_case_with_id_parameters() {
        let messages = findings(&document("/v1/dataExports/{id}", operation(), json!({})));
        let api_01: Vec<&String> = messages
            .iter()
            .filter(|m| m.ends_with("(API-01)"))
            .collect();
        assert_eq!(api_01.len(), 2, "{messages:#?}");
        let unversioned = findings(&document("/things", operation(), json!({})));
        assert_eq!(unversioned, ["/things isn't under /v1 (API-01)"]);
    }

    #[test]
    fn api_05_properties_are_snake_case() {
        let schemas = json!({ "Export": { "properties": { "createdAt": {}, "items": {
            "type": "array", "items": { "properties": { "Size": {} } },
        } } } });
        let messages = findings(&document("/v1/exports", operation(), schemas));
        assert_eq!(
            messages,
            [
                "schema Export: the property createdAt isn't snake_case (API-05)",
                "schema Export.items: the property Size isn't snake_case (API-05)",
            ]
        );
    }

    #[test]
    fn api_05_properties_of_inline_schemas_are_snake_case() {
        let mut inline = operation();
        inline["responses"]["200"]["content"] = json!({ "application/json": { "schema": {
            "type": "object", "properties": { "nextCursor": {} },
        } } });
        let messages = findings(&document("/v1/things", inline, json!({})));
        assert_eq!(
            messages,
            [
                "GET /v1/things 200 application/json: the property nextCursor isn't snake_case (API-05)"
            ]
        );
    }

    #[test]
    fn api_05_the_properties_of_each_place_that_holds_a_schema_are_snake_case() {
        // At each place, a schema whose one property is named after the place, in camelCase.
        let camel = |name: &str| json!({ "properties": { name: {} } });
        let mut get = operation();
        get["parameters"] = json!([
            { "$ref": "#/components/parameters/Shared" },
            { "name": "filter", "in": "query", "content": {
                "application/json": { "schema": camel("inParameterContent") },
            } },
        ]);
        get["responses"]["200"]["headers"] =
            json!({ "X-Thing": { "schema": camel("inResponseHeader") } });
        get["responses"]["200"]["content"] = json!({
            "text/event-stream": { "x-itemSchema": camel("inItemSchema") },
            "multipart/mixed": { "schema": {}, "encoding": { "part": { "headers": {
                "X-Part": { "schema": camel("inEncodingHeader") },
            } } } },
        });
        let mut everywhere = document("/v1/things", get, json!({}));
        everywhere["components"]["parameters"] = json!({ "Shared": {
            "name": "q", "in": "query", "schema": camel("inParameter"),
        } });
        everywhere["components"]["headers"] =
            json!({ "X-Shared": { "schema": camel("inHeader") } });
        everywhere["components"]["requestBodies"] = json!({ "Body": { "content": {
            "application/json": { "schema": camel("inRequestBody") },
        } } });
        everywhere["components"]["responses"] = json!({ "TimedOut": {
            "description": "`request.timed_out`: Request timed out.",
            "content": { "application/problem+json": { "schema": { "allOf": [
                { "properties": { "code": { "enum": ["request.timed_out"] } } },
                camel("inProblem"),
            ] } } },
        } });

        let mut found: Vec<String> = findings(&everywhere)
            .into_iter()
            .filter(|message| message.ends_with("(API-05)"))
            .filter_map(|message| {
                let (_, rest) = message.split_once("the property ")?;
                Some(rest.split_once(' ')?.0.to_owned())
            })
            .collect();
        found.sort();

        assert_eq!(
            found,
            [
                "inEncodingHeader",
                "inHeader",
                "inItemSchema",
                "inParameter",
                "inParameterContent",
                "inProblem",
                "inRequestBody",
                "inResponseHeader",
            ]
        );
    }

    #[test]
    fn api_05_the_properties_of_each_schema_inside_a_schema_are_snake_case() {
        let ones = [
            "items",
            "additionalProperties",
            "contentSchema",
            "not",
            "if",
            "then",
            "else",
            "contains",
            "propertyNames",
            "unevaluatedItems",
            "unevaluatedProperties",
        ];
        let named = ["$defs", "patternProperties", "dependentSchemas"];
        let listed = ["allOf", "anyOf", "oneOf", "prefixItems"];
        // Under each keyword, a schema whose property is named after the keyword, in camelCase.
        let name = |key: &str| {
            let key = key.trim_start_matches('$');
            format!("in{}{}", key[..1].to_ascii_uppercase(), &key[1..])
        };
        let camel = |key: &str| json!({ "properties": { name(key): {} } });
        let mut thing = json!({});
        for key in ones {
            thing[key] = camel(key);
        }
        for key in named {
            thing[key] = json!({ "a": camel(key) });
        }
        for key in listed {
            thing[key] = json!([camel(key)]);
        }

        let mut found = findings(&document(
            "/v1/things",
            operation(),
            json!({ "Thing": thing }),
        ));
        found.sort();

        let mut expected: Vec<String> = ones
            .iter()
            .chain(&named)
            .chain(&listed)
            .map(|key| {
                let name = name(key);
                format!("schema Thing: the property {name} isn't snake_case (API-05)")
            })
            .collect();
        expected.sort();
        assert_eq!(found, expected);
    }

    #[test]
    fn api_17_every_operation_states_its_access_and_every_response_a_description() {
        let mut bare = operation();
        bare.as_object_mut().unwrap().remove("x-access");
        bare["responses"]["200"] = json!({ "content": { "application/json": { "schema": {} } } });
        let messages = findings(&document("/v1/things", bare, json!({})));
        assert_eq!(
            messages,
            [
                "GET /v1/things doesn't state its access level in x-access (API-17)",
                "GET /v1/things answers 200 with no description, which OpenAPI requires (API-17)",
            ]
        );
    }

    #[test]
    fn err_13_every_error_response_lists_its_codes_and_its_description_holds_each() {
        let mut undocumented = operation();
        undocumented["responses"]["503"]["description"] = json!("Unavailable.");
        undocumented["responses"]["404"] = json!({ "description": "Not found." });
        let messages = findings(&document("/v1/things", undocumented, json!({})));
        assert_eq!(
            messages,
            [
                "GET /v1/things answers 404 without a problem that lists its codes (ERR-13)",
                "GET /v1/things: the 503 response's description doesn't hold request.timed_out \
                 between backticks (ERR-13)",
            ]
        );
    }

    #[test]
    fn err_13_a_response_lists_each_code_once() {
        let mut twice = operation();
        twice["responses"]["503"]["content"]["application/problem+json"]["schema"]["allOf"][1]["properties"]
            ["code"]["enum"] = json!(["request.timed_out", "request.timed_out"]);
        let messages = findings(&document("/v1/things", twice, json!({})));
        assert_eq!(
            messages,
            ["GET /v1/things: the 503 response lists the code request.timed_out twice (ERR-13)"]
        );
    }

    #[test]
    fn err_03_a_public_route_lists_no_403_but_its_origin_s() {
        let forbidden = |codes: &[&str]| {
            let mut public = operation();
            let description: Vec<String> =
                codes.iter().map(|code| format!("`{code}`: No.")).collect();
            public["responses"]["403"] = json!({
                "description": description.join(" "),
                "content": { "application/problem+json": { "schema": { "allOf": [
                    { "properties": { "code": { "enum": codes } } },
                ] } } },
            });
            public
        };
        let origin = forbidden(&["request.origin_not_allowed"]);
        let denied = forbidden(&["request.origin_not_allowed", "request.permission_denied"]);
        let mut signed_in = denied.clone();
        signed_in["x-access"] = json!("user");

        assert_eq!(
            findings(&document("/v1/things", origin, json!({}))),
            Vec::<String>::new()
        );
        assert_eq!(
            findings(&document("/v1/things", denied, json!({}))),
            [
                "GET /v1/things is public, and lists the 403 request.permission_denied: a caller \
                 without a credential gets a 401, and a 403 only for its origin (ERR-03)"
            ]
        );
        assert_eq!(
            findings(&document("/v1/things", signed_in, json!({}))),
            Vec::<String>::new()
        );
    }

    #[test]
    fn err_13_the_router_s_own_problems_list_their_codes() {
        let mut fallback = document("/v1/things", operation(), json!({}));
        fallback["components"]["responses"] = json!({
            "NotFound": { "description": "Not found." },
        });
        let messages = findings(&fallback);
        assert_eq!(
            messages,
            [
                "the response NotFound answers NotFound without a problem that lists its codes (ERR-13)"
            ]
        );
    }

    #[test]
    fn api_17_every_reference_resolves() {
        let mut dangling = operation();
        dangling["responses"]["200"]["content"] = json!({ "application/json": { "schema": {
            "$ref": "#/components/schemas/Missing",
        } } });
        let messages = findings(&document("/v1/things", dangling, json!({})));
        assert_eq!(
            messages,
            ["the reference #/components/schemas/Missing doesn't resolve (API-17)"]
        );
    }

    #[test]
    fn err_02_codes_are_namespaced_snake_case() {
        let mut badly_named = operation();
        badly_named["responses"]["503"] = json!({
            "description": "`TimedOut`: Request timed out.",
            "content": { "application/problem+json": { "schema": { "allOf": [
                { "properties": { "code": { "enum": ["TimedOut"] } } },
            ] } } },
        });
        let messages = findings(&document("/v1/things", badly_named, json!({})));
        assert_eq!(
            messages,
            ["GET /v1/things: the code TimedOut isn't <namespace>.<snake_case_name> (ERR-02)"]
        );
    }
}
