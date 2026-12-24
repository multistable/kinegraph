// SPDX-License-Identifier: Apache-2.0
//! The line's schema as the contract of a reader in another language: it takes every line that a build of version 1 may write (command line §3).
//!
//! A later build of version 1 may add a word to a set that the page does not call closed, and that never raises the version (command line §3 item 3). So every set of words that the line's schema reaches is opened, by default, wherever it stands, and only the definitions of [`CLOSED`] stay as they are: a set of words is a text, or a whole number never below 0 where its words are numbers, as an edition is, with the words that this build writes as its `examples`; a sum under a tag takes a tag that this build does not know, and still requires its tag; and a sum of cases with no tag, such as a rehearsal's differences, gains the case of one that a later build adds. Both sums keep one rule, [`common`]'s, of what a later case holds of what every case holds. A sum is found by its shape, not by its name, so a set that another formats crate adds is open in the line as soon as the line reaches it. The members that no object of a protocol's files refuses are taken out before, for every such file, by `read_past`. What this build writes is held by its Rust types, which are closed sums, and by the tests of the writer.

use serde_json::{Map, Value, json};

/// The definitions of the line's schema that the page calls closed, each with the page's sentence. The others that the page calls closed are no set of definitions in the line's schema: `format_version` is one constant (command line §3 item 3); the exit classes are written by no line; a leaf's `effect` (command line §7) stands in a description, which the line's `result` holds as a value of any form; and the code and the `answers` that a reason of this build's table gives it are each one constant, where `reason` holds that reason.
pub(crate) const CLOSED: [(&str, &str); 2] = [
    (
        "Code",
        "The seven codes, the eight exit classes and the two values of `answers` are closed (command line §3 item 4).",
    ),
    (
        "Answers",
        "who can clear the refusal, `caller` or `server`; the set is closed (command line §2).",
    ),
];

/// Returns the line's schema `text` as the contract of a reader of version 1: every set of words, but those of [`CLOSED`], is opened.
pub(crate) fn opened(text: &str) -> String {
    let Ok(Value::Object(mut schema)) = serde_json::from_str::<Value>(text) else {
        return text.to_owned();
    };
    let definitions = schema.remove("$defs");
    let mut root = Value::Object(schema);
    open(&mut root);
    if let (Value::Object(root), Some(Value::Object(mut definitions))) = (&mut root, definitions) {
        for (name, definition) in &mut definitions {
            if !CLOSED.iter().any(|(closed, _)| closed == name) {
                open(definition);
            }
        }
        root.insert("$defs".to_owned(), Value::Object(definitions));
    }
    format!("{root:#}\n")
}

/// Opens every set of words in `schema`, from the innermost out: a set of words, a sum under a tag and a sum with no tag, each found by its shape.
fn open(schema: &mut Value) {
    match schema {
        Value::Object(object) => object.values_mut().for_each(open),
        Value::Array(items) => {
            items.iter_mut().for_each(open);
            return;
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => return,
    }
    if !words(schema).is_empty() {
        *schema = open_words(schema);
    } else if let Some(tag) = tag(schema) {
        *schema = open_tag(schema, &tag);
    } else if is_sum(schema) {
        open_sum(schema);
    }
}

/// Returns the cases of `schema`: its `oneOf`, or its `anyOf`, where it has one.
fn cases(schema: &Value) -> Option<&Vec<Value>> {
    (schema.get("oneOf").or_else(|| schema.get("anyOf"))).and_then(Value::as_array)
}

/// Returns the words that a schema of a set of words states, each with its description: a `oneOf` or an `anyOf` of constants, or an `enum`, all texts or all whole numbers. A schema that is no set of words gives none, and so does a set that mixes texts and numbers, which then stays closed, since neither form takes all its words.
fn words(schema: &Value) -> Vec<(Value, Option<String>)> {
    let found = stated_words(schema);
    let texts = found.iter().all(|(word, _)| word.is_string());
    let numbers = found.iter().all(|(word, _)| word.is_u64());
    if texts || numbers { found } else { Vec::new() }
}

/// Returns the constants that a `oneOf`, an `anyOf` or an `enum` of `schema` states, each a text or a whole number, with each one's description; none where a case is no such constant.
fn stated_words(schema: &Value) -> Vec<(Value, Option<String>)> {
    let word = |value: &Value| value.is_string() || value.is_u64();
    if let Some(cases) = cases(schema) {
        let consts: Option<Vec<(Value, Option<String>)>> = cases
            .iter()
            .map(|case| {
                let stated = case.get("const").filter(|value| word(value))?;
                let said = case.get("description").and_then(Value::as_str);
                Some((stated.clone(), said.map(str::to_owned)))
            })
            .collect();
        return consts.unwrap_or_default();
    }
    let listed = schema.get("enum").and_then(Value::as_array);
    listed
        .filter(|words| words.iter().all(word))
        .map_or_default(|words| words.iter().map(|one| (one.clone(), None)).collect())
}

/// Returns a set of words as a text, or as a whole number where its words are numbers, never below 0, since that is the form of the set's words and a later build may add any whole number, with its words as `examples` and each word's sense in its description, which names the word once: before its sense, where the sense does not open with it already.
fn open_words(schema: &Value) -> Value {
    let words = words(schema);
    let senses: Vec<String> = words
        .iter()
        .map(|(word, said)| {
            let named = word
                .as_str()
                .map_or_else(|| format!("`{word}`"), |word| format!("`{word}`"));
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
    let examples: Vec<&Value> = words.iter().map(|(word, _)| word).collect();
    if words.iter().all(|(word, _)| word.is_u64()) {
        json!({"type": "integer", "minimum": 0, "description": description, "examples": examples})
    } else {
        json!({"type": "string", "description": description, "examples": examples})
    }
}

/// Returns the members that every case of `schema` states as one constant, each with the constants that the cases give it.
fn constants(schema: &Value) -> Vec<(String, Vec<Value>)> {
    let Some(cases) = cases(schema) else {
        return Vec::new();
    };
    let members = |case: &Value| case.get("properties").and_then(Value::as_object).cloned();
    let first = cases.first().and_then(members).unwrap_or_default();
    first
        .keys()
        .filter_map(|name| {
            let each: Option<Vec<Value>> = cases
                .iter()
                .map(|case| case.pointer(&format!("/properties/{name}/const")).cloned())
                .collect();
            each.map(|each| (name.clone(), each))
        })
        .collect()
}

/// Returns the tag of a sum under a tag: the one member that every case states as one text, a word of its own in each case. A sum whose cases state a member as a constant of another form, as a line's `ok` is `true` or `false`, has no tag, and is no open sum.
fn tag(schema: &Value) -> Option<String> {
    let texts: Vec<String> = constants(schema)
        .into_iter()
        .filter(|(_, each)| each.iter().all(Value::is_string))
        .map(|(name, _)| name)
        .collect();
    match texts.as_slice() {
        [tag] => Some(tag.clone()),
        [] | [_, _, ..] => None,
    }
}

/// Returns whether `schema` is a sum of cases with no tag: two cases or more, each an object that states its members, and no member that every case states as a constant.
fn is_sum(schema: &Value) -> bool {
    let objects = cases(schema).is_some_and(|cases| {
        cases.len() > 1
            && cases
                .iter()
                .all(|case| case.get("properties").is_some_and(Value::is_object))
    });
    objects && constants(schema).is_empty()
}

/// Returns a sum under `tag` as one object whose `tag` is a text, with the members that the object states beside its cases and what [`common`] says every case holds, which requires the tag where every case requires it: each case that this build knows is stated where `tag` holds its word, and a word that it does not know takes any other members.
fn open_tag(schema: &Value, tag: &str) -> Value {
    let mut known = Vec::new();
    let mut stated = Vec::new();
    for case in cases(schema).into_iter().flatten() {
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
    let (held, needed) =
        cases(schema).map_or_else(|| (Map::new(), Vec::new()), |cases| common(cases));
    let mut open = schema.as_object().cloned().unwrap_or_default();
    open.remove("oneOf");
    open.remove("anyOf");
    open.insert("type".to_owned(), json!("object"));
    let properties = open.entry("properties").or_insert_with(|| json!({}));
    if let Value::Object(properties) = properties {
        for (name, member) in held {
            properties.entry(name).or_insert(member);
        }
        properties.insert(tag.to_owned(), words);
    }
    let required = open.entry("required").or_insert_with(|| json!([]));
    if let Value::Array(required) = required {
        for name in needed {
            if !required.contains(&name) {
                required.push(name);
            }
        }
    }
    open.insert("allOf".to_owned(), Value::Array(stated));
    Value::Object(open)
}

/// Adds to a sum of cases with no tag the case of one that a later build adds, an object that holds what [`common`] says every case holds. The cases become an `anyOf`, since a value of a known case passes the added one too.
fn open_sum(schema: &mut Value) {
    let Value::Object(object) = schema else {
        return;
    };
    let Some(Value::Array(cases)) = object.remove("oneOf").or_else(|| object.remove("anyOf"))
    else {
        return;
    };
    let (properties, needed) = common(&cases);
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

/// Returns what every one of `cases` holds, which a case that a later build adds holds too: each member that every case states, with its form, the keywords of it that every case states alike, or as any value where they agree on none; and the members that every case requires. A member's description is no part of its form, and nor is how many items a list holds (`minItems`, `maxItems`): a later case is not held to a count that only the known cases share. A count that a page states of every case is stated on the type itself, as a deployment refusal's `reasons` is.
fn common(cases: &[Value]) -> (Map<String, Value>, Vec<Value>) {
    let members = |case: &Value| case.get("properties").and_then(Value::as_object).cloned();
    let required = |case: &Value| {
        (case.get("required").and_then(Value::as_array)).map_or_default(Clone::clone)
    };
    let first = cases.first().and_then(members).unwrap_or_default();
    let mut properties = Map::new();
    for (name, stated) in &first {
        let each: Option<Vec<Value>> = (cases.iter())
            .map(|case| members(case).and_then(|members| members.get(name).cloned()))
            .collect();
        let Some(each) = each else {
            continue;
        };
        let alike = match stated {
            Value::Object(keywords) => {
                let shared = keywords.iter().filter(|(keyword, value)| {
                    !matches!(keyword.as_str(), "description" | "minItems" | "maxItems")
                        && each
                            .iter()
                            .all(|one| one.get(keyword.as_str()) == Some(value))
                });
                Value::Object(
                    shared
                        .map(|(keyword, value)| (keyword.clone(), value.clone()))
                        .collect(),
                )
            }
            Value::Null
            | Value::Bool(_)
            | Value::Number(_)
            | Value::String(_)
            | Value::Array(_) => {
                if each.iter().all(|one| one == stated) {
                    stated.clone()
                } else {
                    json!({})
                }
            }
        };
        properties.insert(name.clone(), alike);
    }
    let mut needed = cases.first().map_or_default(required);
    needed.retain(|name| cases.iter().all(|case| required(case).contains(name)));
    (properties, needed)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::words;

    /// A set gives its words where they are all texts or all whole numbers, and none where it mixes both, so that it stays closed.
    ///
    /// Scenario: three sets are read for their words: a `oneOf` of two texts, one of them described; an `enum` of two whole numbers; and a `oneOf` of a text and a whole number.
    ///
    /// Expected behavior:
    /// - the set of texts gives its two texts, in order, the first with its description;
    /// - the set of whole numbers gives its two numbers, in order;
    /// - the set that mixes a text and a number gives no word.
    #[test]
    fn a_set_of_texts_or_of_numbers_gives_its_words_and_a_mixed_one_none() {
        let texts = json!({"oneOf": [
            {"const": "pending", "description": "not yet started"},
            {"const": "running"},
        ]});
        let numbers = json!({"enum": [1, 2]});
        let mixed = json!({"oneOf": [{"const": "pending"}, {"const": 1}]});

        assert_eq!(
            words(&texts),
            vec![
                (json!("pending"), Some("not yet started".to_owned())),
                (json!("running"), None),
            ]
        );
        assert_eq!(words(&numbers), vec![(json!(1), None), (json!(2), None)]);
        assert_eq!(words(&mixed), vec![]);
    }
}
