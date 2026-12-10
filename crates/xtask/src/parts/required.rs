//! What `check-removable` reads of the OpenAPI document of a run's copy before its checks
//! (API-05, ADR-0281): a field that a part adds to the answer of a module that a fork keeps
//! without the part is absent from that fork's answers, so the repository's document requires no
//! such field. Of each schema that both documents hold among their components, under one name, it
//! finds each property that the repository's schema lists in its `required` and that the copy's
//! schema doesn't hold among its `properties`. It reads no schema but the components' own, and of
//! each its `required` and its `properties` alone.

use serde_json::Value;

/// Each property, as `<component>.<property>`, that `repository` requires of a component that
/// `copy` holds without it.
pub(super) fn dropped(repository: &Value, copy: &Value) -> Vec<String> {
    let mut found = Vec::new();
    for (name, schema) in repository["components"]["schemas"]
        .as_object()
        .into_iter()
        .flatten()
    {
        let Some(kept) = copy["components"]["schemas"].get(name) else {
            continue;
        };
        for property in schema["required"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if kept["properties"].get(property).is_none() {
                found.push(format!("{name}.{property}"));
            }
        }
    }
    found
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
}
