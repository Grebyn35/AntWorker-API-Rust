//! What `check-removable` reads of the OpenAPI document of a run's copy before its checks
//! (ADR-0281): a field that a part adds to the answer of a module that a fork keeps without the
//! part is absent from that fork's answers, so the repository's document requires no such field.
//!
//! Of each schema that both documents hold among their components, under one name, it reads the
//! places: the schema itself, and, of each place, the schema of each of its `properties`, its
//! `items`, its `additionalProperties` and its `contentSchema` that isn't a `$ref`, each named by
//! its path from the component, such as `List_Member.items/items`. A place requires what its
//! `required` lists, and holds what its `properties` lists, itself and in each member of its `allOf`
//! that isn't a `$ref`, whose own places are the place's. At each place that both schemas have, it
//! finds each property that the repository's requires and the copy's doesn't hold.
//!
//! It reads nothing else, and refuses, at any place of the repository's components, a member of a
//! `oneOf` or an `anyOf` that lists `properties` or `required` at a place within it, whose places
//! it can't name: a removal can take another member out from before it.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

/// The places of a component, by their paths, each with the schemas that the check reads as it:
/// the place's own, and the members of its `allOf` that aren't a `$ref`.
type Places<'a> = BTreeMap<String, Vec<&'a Value>>;

/// Each property, as `<path>.<property>`, that `repository` requires at a place of a component
/// that `copy` holds without it, and each form of `repository`'s components that the module's
/// comment says the check refuses.
pub(super) fn dropped(repository: &Value, copy: &Value) -> Vec<String> {
    let mut found = Vec::new();
    for (name, schema) in repository["components"]["schemas"]
        .as_object()
        .into_iter()
        .flatten()
    {
        let mut places = Places::new();
        read(schema, name.clone(), &mut places, &mut found);
        let Some(kept) = copy["components"]["schemas"].get(name) else {
            continue;
        };
        let mut held = Places::new();
        read(kept, name.clone(), &mut held, &mut Vec::new());
        for (path, parts) in &places {
            let Some(copy_parts) = held.get(path) else {
                continue;
            };
            let holds = names(copy_parts, "properties");
            for property in names(parts, "required") {
                if !holds.contains(&property) {
                    found.push(format!("{path}.{property}"));
                }
            }
        }
    }
    found
}

/// Adds `schema`, at `path`, and the places within it to `places`, and what the check refuses of
/// it to `refused`. A `$ref` is no place.
fn read<'a>(schema: &'a Value, path: String, places: &mut Places<'a>, refused: &mut Vec<String>) {
    if schema.get("$ref").is_some() {
        return;
    }
    let members = schema["allOf"].as_array().into_iter().flatten();
    let parts: Vec<&Value> = std::iter::once(schema)
        .chain(members.filter(|member| member.get("$ref").is_none()))
        .collect();
    for part in &parts {
        for key in ["oneOf", "anyOf"] {
            if part[key].as_array().into_iter().flatten().any(lists_fields) {
                refused.push(format!(
                    "{path}: a member of its {key} that the check doesn't read"
                ));
            }
        }
        for (property, field) in part["properties"].as_object().into_iter().flatten() {
            read(field, format!("{path}.{property}"), places, refused);
        }
        for key in ["items", "additionalProperties", "contentSchema"] {
            if part[key].is_object() {
                read(&part[key], format!("{path}/{key}"), places, refused);
            }
        }
    }
    places.entry(path).or_default().extend(parts);
}

/// Whether `member`, a member of a `oneOf` or an `anyOf`, lists `properties` or `required` at a
/// place within it. A `$ref` has no place.
fn lists_fields(member: &Value) -> bool {
    let mut places = Places::new();
    read(member, String::new(), &mut places, &mut Vec::new());
    places
        .values()
        .flatten()
        .any(|part| part.get("properties").is_some() || part.get("required").is_some())
}

/// The names that `key` gives in `parts`: the members of their `required`, or the keys of their
/// `properties`.
fn names(parts: &[&Value], key: &str) -> BTreeSet<String> {
    parts
        .iter()
        .flat_map(|part| match &part[key] {
            Value::Array(items) => items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect::<Vec<_>>(),
            Value::Object(members) => members.keys().cloned().collect(),
            _ => Vec::new(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// An object schema that holds `properties`, each a string, and requires `required`.
    fn object(properties: &[&str], required: &[&str]) -> Value {
        let properties: serde_json::Map<String, Value> = properties
            .iter()
            .map(|name| ((*name).to_owned(), json!({ "type": "string" })))
            .collect();
        json!({ "type": "object", "properties": properties, "required": required })
    }

    /// A document whose components are `schemas`.
    fn components(schemas: Value) -> Value {
        json!({ "components": { "schemas": schemas } })
    }

    /// A document whose one component, `Member`, holds `properties` and requires `required`.
    fn document(properties: &[&str], required: &[&str]) -> Value {
        components(json!({ "Member": object(properties, required) }))
    }

    /// A document whose one component, `Entry`, is an `allOf` of a reference and of an object
    /// that holds `properties` and requires `required`.
    fn composed(properties: &[&str], required: &[&str]) -> Value {
        components(json!({ "Entry": {
            "allOf": [{ "$ref": "#/components/schemas/Base" }, object(properties, required)],
        } }))
    }

    /// A document whose components hold an object of `properties` that requires `required` in a
    /// property, in a list's items, and in a frame's `contentSchema`.
    fn nested(properties: &[&str], required: &[&str]) -> Value {
        let inner = object(properties, required);
        components(json!({
            "Outer": { "type": "object", "properties": { "inner": inner } },
            "List_Member": { "type": "object", "properties": {
                "items": { "type": "array", "items": inner },
            } },
            "Frame": { "type": "object", "properties": {
                "data": { "type": "string", "contentSchema": inner },
            } },
        }))
    }

    #[test]
    fn arch_07_a_property_that_the_repository_requires_and_a_copy_leaves_out_is_found() {
        let repository = document(&["user_id", "nickname"], &["user_id", "nickname"]);
        let copy = document(&["user_id"], &["user_id"]);

        assert_eq!(dropped(&repository, &copy), ["Member.nickname"]);
    }

    #[test]
    fn arch_07_a_property_that_no_schema_requires_or_that_the_copy_holds_is_not() {
        let repository = document(&["user_id", "nickname"], &["user_id"]);
        let copy = document(&["user_id"], &["user_id"]);
        let kept = document(&["user_id", "nickname"], &["user_id", "nickname"]);

        assert!(dropped(&repository, &copy).is_empty());
        assert!(dropped(&kept, &kept).is_empty());
    }

    #[test]
    fn arch_07_a_component_that_the_copy_lacks_is_not_read() {
        let repository = document(&["user_id", "nickname"], &["user_id", "nickname"]);
        let copy = components(json!({}));

        assert!(dropped(&repository, &copy).is_empty());
    }

    #[test]
    fn arch_07_the_members_of_an_all_of_are_read_as_its_own() {
        let repository = composed(&["action", "nickname"], &["action", "nickname"]);
        let copy = composed(&["action"], &["action"]);

        assert_eq!(dropped(&repository, &copy), ["Entry.nickname"]);
        assert!(dropped(&repository, &repository).is_empty());
    }

    #[test]
    fn arch_07_a_property_s_object_a_list_s_items_and_a_frame_s_content_are_read() {
        let repository = nested(&["user_id", "nickname"], &["user_id", "nickname"]);
        let copy = nested(&["user_id"], &["user_id"]);
        let without = components(json!({
            "Outer": { "type": "object", "properties": {} },
            "List_Member": { "type": "object", "properties": {} },
            "Frame": { "type": "object", "properties": {} },
        }));

        assert_eq!(
            dropped(&repository, &copy),
            [
                "Frame.data/contentSchema.nickname",
                "List_Member.items/items.nickname",
                "Outer.inner.nickname",
            ]
        );
        assert!(dropped(&repository, &repository).is_empty());
        // A place that the copy lacks, as a component that it lacks, is not read.
        assert!(dropped(&repository, &without).is_empty());
    }

    #[test]
    fn arch_07_an_object_of_additional_properties_is_read() {
        let map = |properties: &[&str]| {
            components(json!({ "Map": {
                "type": "object",
                "additionalProperties": object(properties, properties),
            } }))
        };

        assert_eq!(
            dropped(&map(&["user_id", "nickname"]), &map(&["user_id"])),
            ["Map/additionalProperties.nickname"]
        );
    }

    #[test]
    fn arch_07_a_one_of_or_an_any_of_member_that_lists_fields_is_refused() {
        let reference = json!({ "$ref": "#/components/schemas/Member" });
        let repository = components(json!({
            // A member that lists `properties` alone, and one that lists `required` alone.
            "Properties": { "oneOf": [{ "type": "object", "properties": { "a": {} } }] },
            "Required": { "anyOf": [{ "required": ["a"] }] },
            // Fields at a place within the member, the member at a place within the schema, and
            // the member in an `allOf`'s.
            "Deep": { "oneOf": [{ "type": "array", "items": { "required": ["a"] } }] },
            "Nested": { "type": "object", "properties": {
                "inner": { "oneOf": [{ "required": ["a"] }] },
            } },
            "Composed": { "allOf": [{ "oneOf": [{ "required": ["a"] }] }] },
            // A reference, and a member without fields, as an optional reference's `null`.
            "Kept": { "type": "object", "properties": {
                "terms": { "oneOf": [reference.clone(), { "type": "null" }] },
                "catalog": { "anyOf": [reference] },
            } },
        }));

        assert_eq!(
            dropped(&repository, &repository),
            [
                "Composed: a member of its oneOf that the check doesn't read",
                "Deep: a member of its oneOf that the check doesn't read",
                "Nested.inner: a member of its oneOf that the check doesn't read",
                "Properties: a member of its oneOf that the check doesn't read",
                "Required: a member of its anyOf that the check doesn't read",
            ]
        );
    }

    #[test]
    fn arch_07_the_repository_s_document_holds_nothing_that_the_comparison_refuses() {
        let bytes = crate::repo::read(&crate::copy::root().join("openapi.json")).unwrap();
        let document: Value = serde_json::from_slice(&bytes).unwrap();

        assert_eq!(dropped(&document, &document), Vec::<String>::new());
    }
}
