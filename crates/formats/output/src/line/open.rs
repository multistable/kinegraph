// SPDX-License-Identifier: Apache-2.0
//! The line's schema as the contract of a reader in another language: it takes every line that a build of version 1 may write (command line §3).
//!
//! A later build of version 1 may add a field, a key of details, a key to a case and a word to a set that the page does not call closed, and none of these raises the version (command line §3 item 3). So the published schema states such a set as a text, with the words that this build writes as its `examples`; a sum of cases with no tag, such as a rehearsal's differences, gains the case of one that a later build adds; and no object in it refuses a member: a case states no member as `false`, and a set of cases that did becomes an `anyOf`, where a value is judged by the case that it is. The sets that the page calls closed stay closed: the codes, `answers`, and, of a reason that this build knows, the code and the `answers` that its table gives it. What this build writes is held by its Rust types, which are closed sums, and by the tests of the writer.

use serde_json::{Map, Value, json};

/// The definitions of the line's schema that are sets of words that the page does not call closed (command line §2, §5, §8), and a principal's role and a permission, which `forbidden`'s details and the check `space` carry and which neither the command line page nor principals §3 calls closed.
const OPEN_WORDS: [&str; 11] = [
    "CredentialWhy",
    "CredentialSource",
    "UnreachableWhy",
    "ListenWhy",
    "Layer",
    "Source",
    "Named",
    "CheckId",
    "NotRun",
    "Role",
    "Permission",
];

/// The definitions of the line's schema that are sums under a tag whose words the page does not call closed, each with its tag: `file_unreadable`'s `why` (command line §5), a check's `outcome` (command line §8), an event's name (command line §1), how a rehearsal stopped, and the reason of what a scenario's refusal finds (scenario §6).
const OPEN_TAGS: [(&str, &str); 5] = [
    ("FileUnreadable", "why"),
    ("DoctorCheck", "outcome"),
    ("Event", "event"),
    ("Rehearsed", "stopped"),
    ("Unfit", "reason"),
];

/// The definitions of the line's schema that are sums of cases with no tag, of a set that a later build may add a case to: a difference, by the expectation that it is of (scenario §6), and what a check found, by the check, of which a later build may add a row (command line §8).
const OPEN_SUMS: [&str; 2] = ["Difference", "DoctorFound"];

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
        for name in OPEN_SUMS {
            if let Some(cases) = definitions.get_mut(name) {
                open_sum(cases);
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

/// Returns a set of words as a text, with its words as `examples` and each word's sense in its description, which names the word once: before its sense, where the sense does not open with it already.
fn open_words(schema: &Value) -> Value {
    let words = words(schema);
    let senses: Vec<String> = words
        .iter()
        .map(|(word, said)| {
            let named = format!("`{word}`");
            match said {
                Some(said) if said.starts_with(&named) => said.clone(),
                Some(said) => format!("{named}: {said}"),
                None => named,
            }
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

/// Returns a sum under `tag` as one object whose `tag` is a text, with the members that the object states beside its cases: each case that this build knows is stated where `tag` holds its word, and a word that it does not know takes any members.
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
    let mut open = schema.as_object().cloned().unwrap_or_default();
    open.remove("oneOf");
    open.insert("type".to_owned(), json!("object"));
    let properties = open.entry("properties").or_insert_with(|| json!({}));
    if let Value::Object(properties) = properties {
        properties.insert(tag.to_owned(), words);
    }
    let required = open.entry("required").or_insert_with(|| json!([]));
    if let Value::Array(required) = required
        && !required.contains(&json!(tag))
    {
        required.push(json!(tag));
    }
    open.insert("allOf".to_owned(), Value::Array(stated));
    Value::Object(open)
}

/// Adds to a sum of cases with no tag the case of one that a later build adds: an object with the members that every case holds, each as every case states it where they agree and as any value where they do not, of which those that every case requires are required. The cases become an `anyOf`, since a value of a known case passes the added one too.
fn open_sum(schema: &mut Value) {
    let Value::Object(object) = schema else {
        return;
    };
    let Some(Value::Array(cases)) = object.remove("oneOf").or_else(|| object.remove("anyOf"))
    else {
        return;
    };
    let unsaid = |member: &Value| {
        let mut member = member.clone();
        if let Value::Object(keywords) = &mut member {
            keywords.remove("description");
        }
        member
    };
    let members = |case: &Value| case.get("properties").and_then(Value::as_object).cloned();
    let required = |case: &Value| {
        (case.get("required").and_then(Value::as_array)).map_or_default(Clone::clone)
    };
    let first = cases.first().and_then(members).unwrap_or_default();
    let mut properties = Map::new();
    for (name, stated) in &first {
        let each: Vec<Option<Value>> = (cases.iter())
            .map(|case| members(case).and_then(|members| members.get(name).map(unsaid)))
            .collect();
        if each.iter().all(Option::is_some) {
            let agreed = each.iter().all(|one| *one == Some(unsaid(stated)));
            properties.insert(
                name.clone(),
                if agreed { unsaid(stated) } else { json!({}) },
            );
        }
    }
    let mut needed = cases.first().map_or_default(required);
    needed.retain(|name| cases.iter().all(|case| required(case).contains(name)));
    let later = json!({
        "type": "object",
        "description": "Of a case that a later build of version 1 adds: the members that every case holds.",
        "properties": properties,
        "required": needed,
    });
    let mut all = cases;
    all.push(later);
    object.insert("anyOf".to_owned(), Value::Array(all));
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
