// SPDX-License-Identifier: Apache-2.0
//! That every number of a published schema states its least and its most (types §2.6), so that a reader in another language refuses what the engine's reader refuses: each written from a type, by the format that the type gives it, and each written by hand, by the format that its schema gives it.

use kinegraph_output::generated;
use serde_json::Value;

/// The definitions that are a value or a part of one (document §4), whose numbers are any number that JSON writes, and so state no least and no most.
const VALUES: [&str; 3] = ["/$defs/Literal", "/$defs/Comparand", "/$defs/Value"];

/// Returns whether `schema` is a number's: of `type` `integer` or `number`, alone or among others.
fn is_number(schema: &Value) -> bool {
    let numeric = |name: &Value| matches!(name.as_str(), Some("integer" | "number"));
    match schema.get("type") {
        Some(Value::Array(types)) => types.iter().any(numeric),
        Some(name) => numeric(name),
        None => false,
    }
}

/// Returns whether the number's `schema` states its least and its most: a `minimum` and a `maximum`, or the one `const` or the `enum` that it may be.
fn states_least_and_most(schema: &Value) -> bool {
    let has = |keyword: &str| schema.get(keyword).is_some();
    (has("minimum") && has("maximum")) || has("const") || has("enum")
}

/// Returns the pointer of each number in `schema`, at `at`, that states no least and most, but those within a value's definition.
fn unstated(schema: &Value, at: &str) -> Vec<String> {
    let within = |value: &&str| at == *value || at.starts_with(&format!("{value}/"));
    if VALUES.iter().any(within) {
        return Vec::new();
    }
    let mut found = Vec::new();
    if is_number(schema) && !states_least_and_most(schema) {
        found.push(at.to_owned());
    }
    let pointer = |key: &str| format!("{at}/{}", key.replace('~', "~0").replace('/', "~1"));
    match schema {
        Value::Object(members) => {
            for (key, member) in members {
                found.extend(unstated(member, &pointer(key)));
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                found.extend(unstated(item, &format!("{at}/{index}")));
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
    found
}

/// Every number of a published schema, but one within a value, states its least and its most.
///
/// Scenario: each schema that `generated` writes under `contracts/schemas/` is walked, and each of its numbers, of `type` `integer` or `number`, is looked at, but those under the definitions of a value, `Literal`, `Comparand` and `Value`.
///
/// Expected behavior:
/// - each states a `minimum` and a `maximum`, or a `const` or an `enum`, so that no line is listed.
#[test]
fn every_published_number_but_a_value_states_its_least_and_its_most() {
    let mut listed = Vec::new();
    for file in generated() {
        if !file.path.starts_with("contracts/schemas/") {
            continue;
        }
        let schema: Value = serde_json::from_str(&file.text).unwrap();
        for at in unstated(&schema, "") {
            listed.push(format!(
                "`{}` at `{at}` states no least and most",
                file.path
            ));
        }
    }

    assert!(listed.is_empty(), "{}", listed.join("\n"));
}
