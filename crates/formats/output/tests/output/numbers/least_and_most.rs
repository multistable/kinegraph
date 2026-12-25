// SPDX-License-Identifier: Apache-2.0
//! That every number of a published schema states its least and its most (types §2.6), so that a reader in another language refuses what the engine's reader refuses: each written from a type, by the format that the type gives it, and each written by hand, by the format that its schema gives it. And that none states as its most the one of a type held in 8 or 16 bits, which `state_most` does not take, and which no page gives, nor one past 4,294,967,295 other than `MOST_AGREED`: types §2.6 gives a published number one of two mosts, by whether it is held in 32 bits.

use kinegraph_output::generated;
use number::MOST_AGREED;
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

/// Returns the most that `schema`, a number's, states where it is the greatest of a type held in 8 or 16 bits, `u8`, `u16`, `i8` or `i16`, which that type states of itself; none where it states another or none.
fn narrow_most(schema: &Value) -> Option<u64> {
    let narrow = [
        u64::from(u8::MAX),
        u64::from(u16::MAX),
        u64::from(i8::MAX.unsigned_abs()),
        u64::from(i16::MAX.unsigned_abs()),
    ];
    let most = schema.get("maximum").and_then(Value::as_u64)?;
    narrow.contains(&most).then_some(most)
}

/// Returns the most that `schema`, a number's, states where it is past 4,294,967,295, the most of a whole number held in 32 bits, and is not `MOST_AGREED`, the most of every other number (types §2.6); none where it states one of the two, one below, or none.
fn stray_most(schema: &Value) -> Option<&Value> {
    let most = schema.get("maximum")?;
    let past = most.as_f64().is_some_and(|most| most > f64::from(u32::MAX));
    (past && most.as_u64() != Some(MOST_AGREED)).then_some(most)
}

/// Returns what is wrong with each number in `schema`, at `at`, that states no least and most, a most of a type held in 8 or 16 bits, or a most past 32 bits other than `MOST_AGREED`, each with its pointer, but those within a value's definition.
fn unstated(schema: &Value, at: &str) -> Vec<String> {
    let within = |value: &&str| at == *value || at.starts_with(&format!("{value}/"));
    if VALUES.iter().any(within) {
        return Vec::new();
    }
    let mut found = Vec::new();
    if is_number(schema) && !states_least_and_most(schema) {
        found.push(format!("at `{at}` states no least and most"));
    }
    if is_number(schema)
        && let Some(most) = narrow_most(schema)
    {
        found.push(format!(
            "at `{at}` states {most}, the most of a type held in 8 or 16 bits"
        ));
    }
    if is_number(schema)
        && let Some(most) = stray_most(schema)
    {
        found.push(format!(
            "at `{at}` states {most}, past 4,294,967,295 and not {MOST_AGREED}"
        ));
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

/// Every number of a published schema, but one within a value, states its least and its most, and none states a most that no page gives: the most of a type held in 8 or 16 bits, or one past 4,294,967,295 other than `MOST_AGREED`.
///
/// Scenario: each schema that `generated` writes under `contracts/schemas/` is walked, and each of its numbers, of `type` `integer` or `number`, is looked at, but those under the definitions of a value, `Literal`, `Comparand` and `Value`.
///
/// Expected behavior:
/// - each states a `minimum` and a `maximum`, or a `const` or an `enum`;
/// - none states as its `maximum` 255, 65,535, 127 or 32,767, the greatest of `u8`, `u16`, `i8` and `i16`;
/// - none states as its `maximum` a number past 4,294,967,295 other than `MOST_AGREED`, 9,007,199,254,740,991;
/// - so no line is listed.
#[test]
fn every_published_number_but_a_value_states_its_least_and_its_most() {
    let mut listed = Vec::new();
    for file in generated() {
        if !file.path.starts_with("contracts/schemas/") {
            continue;
        }
        let schema: Value = serde_json::from_str(&file.text).unwrap();
        for wrong in unstated(&schema, "") {
            listed.push(format!("`{}` {wrong}", file.path));
        }
    }

    assert!(listed.is_empty(), "{}", listed.join("\n"));
}
