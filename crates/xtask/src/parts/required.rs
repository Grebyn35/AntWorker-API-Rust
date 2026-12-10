//! What `check-removable` reads of the OpenAPI document of a run's copy before its checks
//! (ADR-0281): a field that a part adds to the answer of a module that a fork keeps without the
//! part is absent from that fork's answers, so the repository's document requires no such field.
//! Of each schema that both documents hold among their components, under one name, it finds each
//! property that the repository's schema requires and that the copy's schema doesn't hold. A
//! schema requires what its `required` lists, and holds what its `properties` lists, itself and in
//! each member of its `allOf` that isn't a `$ref`. It reads nothing else, and refuses, of the
//! repository's components, a member of a `oneOf` or an `anyOf` that isn't a `$ref`, and a
//! property whose own schema lists a `required`, whose fields it can't read.

use std::collections::BTreeSet;

use serde_json::Value;

/// Each property, as `<component>.<property>`, that `repository` requires of a component that
/// `copy` holds without it, and each form of `repository`'s components that the module's comment
/// says the check refuses.
pub(super) fn dropped(repository: &Value, copy: &Value) -> Vec<String> {
    let mut found = Vec::new();
    for (name, schema) in repository["components"]["schemas"]
        .as_object()
        .into_iter()
        .flatten()
    {
        found.extend(unread(name, schema));
        let Some(kept) = copy["components"]["schemas"].get(name) else {
            continue;
        };
        let held = names(kept, "properties");
        for property in names(schema, "required") {
            if !held.contains(&property) {
                found.push(format!("{name}.{property}"));
            }
        }
    }
    found
}

/// The schemas whose `required` and `properties` the check reads of `schema`: itself, and each
/// member of its `allOf` that isn't a `$ref`.
fn read(schema: &Value) -> impl Iterator<Item = &Value> {
    let members = schema["allOf"].as_array().into_iter().flatten();
    std::iter::once(schema).chain(members.filter(|member| member.get("$ref").is_none()))
}

/// The names that `key` gives in what the check reads of `schema`: the members of `required`, or
/// the keys of `properties`.
fn names(schema: &Value, key: &str) -> BTreeSet<String> {
    read(schema)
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

/// What the check refuses of the component `name`, whose schema is `schema`.
fn unread(name: &str, schema: &Value) -> Vec<String> {
    let mut refused = Vec::new();
    for key in ["oneOf", "anyOf"] {
        if schema[key]
            .as_array()
            .into_iter()
            .flatten()
            .any(|member| member.get("$ref").is_none())
        {
            refused.push(format!(
                "{name}: a member of its {key} that the check doesn't read"
            ));
        }
    }
    for part in read(schema) {
        for (property, field) in part["properties"].as_object().into_iter().flatten() {
            if field.get("required").is_some() {
                refused.push(format!(
                    "{name}.{property}: an object whose required fields the check doesn't read"
                ));
            }
        }
    }
    refused
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A document whose one component, `Member`, holds `properties` and requires `required`.
    fn document(properties: &[&str], required: &[&str]) -> Value {
        let properties: serde_json::Map<String, Value> = properties
            .iter()
            .map(|name| ((*name).to_owned(), json!({ "type": "string" })))
            .collect();
        json!({ "components": { "schemas": { "Member": {
            "type": "object",
            "properties": properties,
            "required": required,
        } } } })
    }

    /// A document whose one component, `Entry`, is an `allOf` of a reference and of an object
    /// that holds `properties` and requires `required`.
    fn composed(properties: &[&str], required: &[&str]) -> Value {
        let mut document = document(properties, required);
        let member = document["components"]["schemas"]["Member"].take();
        document["components"]["schemas"] = json!({ "Entry": {
            "allOf": [{ "$ref": "#/components/schemas/Base" }, member],
        } });
        document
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
        let copy = json!({ "components": { "schemas": {} } });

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
    fn arch_07_the_repository_s_document_holds_nothing_that_the_comparison_refuses() {
        let bytes = crate::repo::read(&crate::copy::root().join("openapi.json")).unwrap();
        let document: Value = serde_json::from_slice(&bytes).unwrap();

        assert_eq!(dropped(&document, &document), Vec::<String>::new());
    }

    #[test]
    fn arch_07_a_one_of_or_an_any_of_member_or_a_nested_requirement_is_refused() {
        let inline = json!({ "type": "object", "properties": { "a": { "type": "string" } } });
        let reference = json!({ "$ref": "#/components/schemas/Member" });
        let nested = json!({ "type": "object", "required": ["a"] });
        let repository = json!({ "components": { "schemas": {
            "Either": { "oneOf": [reference.clone(), inline.clone()] },
            "Any": { "anyOf": [inline] },
            "Catalog": { "oneOf": [reference] },
            "Outer": { "type": "object", "properties": { "inner": nested } },
        } } });

        assert_eq!(
            dropped(&repository, &repository),
            [
                "Any: a member of its anyOf that the check doesn't read",
                "Either: a member of its oneOf that the check doesn't read",
                "Outer.inner: an object whose required fields the check doesn't read",
            ]
        );
    }
}
