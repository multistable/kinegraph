// SPDX-License-Identifier: Apache-2.0
//! The line's schema as the contract of a reader in another language: it takes every line that a build of version 1 may write (command line §3).
//!
//! A later build of version 1 may add a field, a key of details, a key to a case and a word to a set that the page does not call closed, and none of these raises the version (command line §3 item 3). So the published schema states such a set as a text, with the words that this build writes as its `examples`, and no object in it refuses a member: a case states no member as `false`, and a set of cases that did becomes an `anyOf`, where a value is judged by the case that it is. The sets that the page calls closed stay closed: the codes, `answers`, and, of a reason that this build knows, the code and the `answers` that its table gives it. What this build writes is held by its Rust types, which are closed sums, and by the tests of the writer.

use serde_json::{Map, Value, json};

/// The definitions of the line's schema that are sets of words that the page does not call closed (command line §2, §5).
const OPEN_WORDS: [&str; 7] = [
    "CredentialWhy",
    "CredentialSource",
    "UnreachableWhy",
    "ListenWhy",
    "Layer",
    "Source",
    "Named",
];

/// The definitions of the line's schema that are sums under a tag whose words the page does not call closed, each with its tag.
const OPEN_TAGS: [(&str, &str); 1] = [("FileUnreadable", "why")];

/// Returns the line's schema `text` as the contract of a reader of version 1: each set of words that the page does not call closed is a text, and no object refuses a member.
pub(crate) fn opened(text: &str) -> String {
    let Ok(mut schema) = serde_json::from_str::<Value>(text) else {
        return text.to_owned();
    };
    if let Some(Value::Object(definitions)) = schema.get_mut("$defs") {
        for name in OPEN_WORDS {
            if let Some(words) = definitions.get_mut(name) {
                *words = open_words(words);
            }
        }
        for (name, tag) in OPEN_TAGS {
            if let Some(cases) = definitions.get_mut(name) {
                *cases = open_tag(cases, tag);
            }
        }
    }
    take_members(&mut schema);
    format!("{schema:#}\n")
}

/// Returns the words that a schema of a set of words states, each with its description: a `oneOf` of constants, or an `enum`.
fn words(schema: &Value) -> Vec<(String, Option<String>)> {
    let consts = (schema.get("oneOf").and_then(Value::as_array)).map_or_default(|cases| {
        cases
            .iter()
            .filter_map(|case| {
                let word = case.get("const")?.as_str()?.to_owned();
                let said = case.get("description").and_then(Value::as_str);
                Some((word, said.map(str::to_owned)))
            })
            .collect::<Vec<_>>()
    });
    let listed = (schema.get("enum").and_then(Value::as_array)).map_or_default(|words| {
        words
            .iter()
            .filter_map(|word| Some((word.as_str()?.to_owned(), None)))
            .collect::<Vec<_>>()
    });
    [consts, listed].concat()
}

/// Returns a set of words as a text, with its words as `examples` and each word's sense in its description.
fn open_words(schema: &Value) -> Value {
    let words = words(schema);
    let senses: Vec<String> = words
        .iter()
        .map(|(word, said)| {
            said.as_ref()
                .map_or_else(|| format!("`{word}`"), |said| format!("`{word}`: {said}"))
        })
        .collect();
    let opening = schema.get("description").and_then(Value::as_str);
    let description = format!(
        "{}The words that this build writes, of a set that a later build may add to: {}",
        opening.map_or_else(String::new, |opening| format!("{opening} ")),
        senses.join(" ")
    );
    let examples: Vec<&str> = words.iter().map(|(word, _)| word.as_str()).collect();
    json!({"type": "string", "description": description, "examples": examples})
}

/// Returns a sum under `tag` as one object whose `tag` is a text: each case that this build knows is stated where `tag` holds its word, and a word that it does not know takes any members.
pub(crate) fn open_tag(schema: &Value, tag: &str) -> Value {
    let cases = schema.get("oneOf").and_then(Value::as_array);
    let mut known = Vec::new();
    let mut stated = Vec::new();
    for case in cases.into_iter().flatten() {
        let Some(word) =
            (case.pointer(&format!("/properties/{tag}/const"))).and_then(Value::as_str)
        else {
            continue;
        };
        let mut then = case.clone();
        if let Some(Value::Object(properties)) = then.get_mut("properties") {
            properties.remove(tag);
        }
        if let Value::Object(object) = &mut then {
            object.remove("type");
        }
        let said = case.get("description").and_then(Value::as_str);
        known.push(json!({"const": word, "description": said}));
        stated.push(json!({
            "if": {"properties": {tag: {"const": word}}, "required": [tag]},
            "then": then,
        }));
    }
    let words = open_words(&json!({"oneOf": known}));
    let mut open = Map::new();
    open.insert("type".to_owned(), json!("object"));
    if let Some(description) = schema.get("description") {
        open.insert("description".to_owned(), description.clone());
    }
    open.insert("properties".to_owned(), json!({tag: words}));
    open.insert("required".to_owned(), json!([tag]));
    open.insert("allOf".to_owned(), Value::Array(stated));
    Value::Object(open)
}

/// Takes from every object of `schema` each member stated `false`, so that an object refuses no member; a `oneOf` whose cases stated one is then an `anyOf`, since a value of a case may now pass another.
fn take_members(schema: &mut Value) {
    match schema {
        Value::Object(object) => {
            let refused = |case: &Value| {
                (case.get("properties").and_then(Value::as_object))
                    .is_some_and(|members| members.values().any(|member| *member == false))
            };
            let any = (object.get("oneOf").and_then(Value::as_array))
                .is_some_and(|cases| cases.iter().any(refused));
            if any && let Some(cases) = object.remove("oneOf") {
                object.insert("anyOf".to_owned(), cases);
            }
            if let Some(Value::Object(members)) = object.get_mut("properties") {
                members.retain(|_, member| *member != false);
            }
            object.values_mut().for_each(take_members);
        }
        Value::Array(items) => items.iter_mut().for_each(take_members),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}
