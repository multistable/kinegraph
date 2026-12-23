// SPDX-License-Identifier: Apache-2.0
//! What makes each case of a schema's `oneOf` refuse a member that another case states and it does not.
//!
//! A type whose cases each carry only their own members, such as an enum written under a tag,
//! has for its schema a `oneOf` of its cases, and JSON Schema takes in each case any member
//! that the case does not name. [`own_members_only`], given as the type's schema transform,
//! makes each case refuse each member that another case states and it does not, and no other: a
//! member that no case states is still taken.

use schemars::Schema;
use serde_json::{Map, Value};

/// Makes the schema of each case of a `oneOf` refuse a member that another case states and it does not, and leaves any other schema as it is. A member that no case states is still taken.
///
/// A case states a member where its `properties` name it. In each case, every member that another case states and it does not is given the schema `false`.
///
/// # Examples
///
/// ```
/// use kinegraph_own_members::own_members_only;
/// use schemars::json_schema;
/// use serde_json::json;
///
/// let mut schema = json_schema!({"oneOf": [
///     {"properties": {"a": {"type": "string"}}},
///     {"properties": {"b": {"type": "number"}}}
/// ]});
/// own_members_only(&mut schema);
/// assert_eq!(schema.as_value(), &json!({"oneOf": [
///     {"properties": {"a": {"type": "string"}, "b": false}},
///     {"properties": {"b": {"type": "number"}, "a": false}}
/// ]}));
/// ```
pub fn own_members_only(schema: &mut Schema) {
    let Some(Value::Array(cases)) = schema.get_mut("oneOf") else {
        return;
    };
    let members = |case: &Value| -> Vec<String> {
        (case.get("properties").and_then(Value::as_object))
            .map_or_default(|properties| properties.keys().cloned().collect())
    };
    let every: Vec<Vec<String>> = cases.iter().map(members).collect();
    for (own, case) in every.iter().zip(cases.iter_mut()) {
        let refused: Vec<&String> = (every.iter().flatten())
            .filter(|member| !own.contains(member))
            .collect();
        if refused.is_empty() {
            continue;
        }
        let Some(case) = case.as_object_mut() else {
            continue;
        };
        let properties = case
            .entry("properties")
            .or_insert_with(|| Value::Object(Map::new()));
        let Some(properties) = properties.as_object_mut() else {
            continue;
        };
        for member in refused {
            properties.insert(member.clone(), Value::Bool(false));
        }
    }
}
