// SPDX-License-Identifier: Apache-2.0
//! The opening of a published schema against the schema that its types give, and the words of a set as the opening reads them.

use serde_json::{Map, Value, json};

use super::{LATER_CASE, LATER_STATES, later_word, opened, words};
use crate::generated::replies;

/// Returns the two later words: a text's and a whole number's, the number's of a set that states no least.
fn later_words() -> [Value; 2] {
    let stated = json!({});
    [
        later_word(&stated, &[(json!("word"), None)]),
        later_word(&stated, &[(json!(1), None)]),
    ]
}

/// Returns the least that `set` states, itself or, where it is a reference, the definition of `definitions` that it refers to; 0 where it states none.
fn least(set: &Map<String, Value>, definitions: &Map<String, Value>) -> Value {
    let referred = (set.get("$ref").and_then(Value::as_str))
        .and_then(|reference| reference.strip_prefix("#/$defs/"))
        .and_then(|name| definitions.get(name));
    (set.get("minimum")
        .or_else(|| referred.and_then(|referred| referred.get("minimum"))))
    .cloned()
    .unwrap_or_else(|| json!(0))
}

/// Returns whether `later` is the later word that the opening gives beside `set`: the text's of [`later_words`], or its whole number's with the least that `set` states, through `definitions` where it is a reference, in the place of 0.
fn is_later_word(
    later: &Value,
    set: &Map<String, Value>,
    definitions: &Map<String, Value>,
) -> bool {
    let [text, mut number] = later_words();
    if let Value::Object(number) = &mut number {
        number.insert("minimum".to_owned(), least(set, definitions));
    }
    *later == text || *later == number
}

/// Returns whether `schema` is the later case that the opening gives a sum under a tag, by its description: that of every such case, or that of a sum of [`LATER_STATES`].
fn is_opened_case(schema: &Value) -> bool {
    let said = schema.get("description");
    said == Some(&json!(LATER_CASE))
        || (LATER_STATES.iter()).any(|(_, _, case, _)| said == Some(&json!(case)))
}

/// Returns whether `schema` is a sum's later case: the opening's, or one that a type states, each of whose descriptions opens as the output tests' predicate reads it.
fn is_later_case(schema: &Value) -> bool {
    (schema.get("description").and_then(Value::as_str))
        .is_some_and(|said| said.starts_with("Of a case that a later build adds"))
}

/// Returns `schema` with its opening undone: each set of words that a reader reads as this build's words alone, with the description that the opening said of both, and each sum without its later case. `definitions` are those of the file that `schema` stands in, through which a set that is a reference states its least.
fn undone(schema: &Value, definitions: &Map<String, Value>) -> Value {
    match schema {
        Value::Array(items) => Value::Array(
            (items.iter())
                .map(|item| undone(item, definitions))
                .collect(),
        ),
        Value::Object(object) => {
            let mut object: Map<String, Value> = (object.iter())
                .map(|(keyword, member)| (keyword.clone(), undone(member, definitions)))
                .collect();
            let cases = object.get("anyOf").and_then(Value::as_array);
            let set = cases.and_then(|cases| match cases.as_slice() {
                [Value::Object(set), later] if is_later_word(later, set, definitions) => {
                    Some(set.clone())
                }
                _ => None,
            });
            if let Some(mut set) = set {
                object.remove("anyOf");
                set.extend(object);
                return Value::Object(set);
            }
            if let Some(Value::Array(cases)) = object.get_mut("anyOf")
                && cases.last().is_some_and(is_opened_case)
            {
                cases.pop();
            }
            Value::Object(object)
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => schema.clone(),
    }
}

/// Returns `schema` with the cases of each sum written as an `anyOf`, as the opening writes those of a sum that takes a later case.
fn as_any_of(schema: &Value) -> Value {
    match schema {
        Value::Array(items) => Value::Array(items.iter().map(as_any_of).collect()),
        Value::Object(object) => Value::Object(
            (object.iter())
                .map(|(keyword, member)| {
                    let keyword = if keyword == "oneOf" { "anyOf" } else { keyword };
                    (keyword.to_owned(), as_any_of(member))
                })
                .collect(),
        ),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => schema.clone(),
    }
}

/// Returns the definitions of `schema`, a file's schema, none where it states none.
fn definitions(schema: &Value) -> Map<String, Value> {
    (schema.get("$defs").and_then(Value::as_object))
        .cloned()
        .unwrap_or_default()
}

/// Returns whether `schema` is a later word that the opening gives, of any least: the text's of [`later_words`], or its whole number's, whatever its `minimum`, which [`is_later_word`] holds to its set's beside the set.
fn is_a_later_word(schema: &Value) -> bool {
    let unbounded = |word: &Value| {
        let mut word = word.clone();
        if let Value::Object(word) = &mut word {
            word.remove("minimum");
        }
        word
    };
    let [text, number] = later_words();
    *schema == text || unbounded(schema) == unbounded(&number)
}

/// Returns how many later words and later cases `schema` holds, the opening's and those that its types state.
fn laters(schema: &Value) -> usize {
    let here = usize::from(is_a_later_word(schema) || is_later_case(schema));
    let inside: usize = match schema {
        Value::Array(items) => items.iter().map(laters).sum(),
        Value::Object(object) => object.values().map(laters).sum(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => 0,
    };
    here + inside
}

/// Each file of a reply, a line or an event is, once its opening is undone, the schema that its types give: the opening adds a later word beside each set of words that a reader reads and a later case to each sum, and changes nothing else.
///
/// Scenario: the schema that its types give each file of a reply, a line or an event is opened as the generator opens it; then the opening is undone, each set's later word and each sum's later case taken out.
///
/// Expected behavior:
/// - each file is the schema that its types give, the cases of a sum written as an `anyOf` in both;
/// - each file holds a later word or a later case, but `reasons.v1.json`, which holds no set that a reader reads but closed ones, and no sum.
#[test]
fn a_reply_s_file_with_its_opening_undone_is_the_schema_that_its_types_give() {
    for reply in replies() {
        let given: Value = serde_json::from_str(&reply.schema).unwrap();
        let open: Value = serde_json::from_str(&opened(&reply.schema, reply.sent)).unwrap();
        let none = reply.path.ends_with("reasons.v1.json");

        assert_eq!(
            as_any_of(&undone(&open, &definitions(&open))),
            as_any_of(&given),
            "{}",
            reply.path
        );
        assert_eq!(laters(&open) == 0, none, "{}", reply.path);
    }
}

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
