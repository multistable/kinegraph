// SPDX-License-Identifier: Apache-2.0
//! What a call takes of an admitted body (API §3, step 5; types §2.5): the body held to its call's definition, `malformed` at the first keyword that it does not meet, in the validator's words; a value that it carries held to a value's bound (bounds §1); read by its type; and the two faults of the program's own, `internal_error`.

use kinegraph_requests::{definition, read_as, validated, value_past_its_bound};
use output::Refusal;
use serde_json::{Map, Value, json};

/// A published schema of the tests' own, whose one definition, `Ask`, takes a text `run`, which it needs, and a whole number `after` of 1 at least, and no other member.
fn published() -> Value {
    json!({"$defs": {"Ask": {
        "type": "object",
        "properties": {"run": {"type": "string"}, "after": {"type": "integer", "minimum": 1}},
        "required": ["run"],
        "additionalProperties": false
    }}})
}

/// A body that its call's definition refuses is `malformed` at the first keyword that it does not meet, in the validator's order and words: where, what was expected, and the kind found.
///
/// Scenario: bodies are held to `Ask`: a `run` that is a number; no `run`; a member that it does not take; and both an `after` of 0 and a `run` that is a number.
///
/// Expected behavior:
/// - each is `malformed`, at `/run`, `/run`, `/x` and `/after`, finding a number, nothing, a number and a number;
/// - each with the place, the words and the kind found of the validator's first unmet keyword.
#[test]
fn a_body_that_its_definition_refuses_is_malformed_at_the_first_keyword_that_it_does_not_meet() {
    let ask = definition(&published(), "Ask");
    for (body, at, found) in [
        (json!({"run": 7}), "/run", "number"),
        (json!({}), "/run", "missing"),
        (json!({"run": "r", "x": 1}), "/x", "number"),
        (json!({"run": 7, "after": 0}), "/after", "number"),
    ] {
        let Err(Refusal::Malformed(details)) =
            validated(ask.as_ref(), "ask", body.as_object().unwrap())
        else {
            panic!("{body} is malformed");
        };
        let said = (
            details.at.as_str().to_owned(),
            details.expected.clone(),
            serde_json::to_value(&details).unwrap()["found"]
                .as_str()
                .unwrap()
                .to_owned(),
        );
        assert_eq!(
            Some(said.clone()),
            crate::replied::first_unmet(&published(), "/$defs/Ask", &body),
            "{body}"
        );
        assert_eq!((said.0.as_str(), said.2.as_str()), (at, found), "{body}");
    }
}

/// A value that a body's member carries is held to a value's bound, in bytes of its canonical form and in depth, and one past it is the details of that member; how deep it nests is said first (bounds §1).
///
/// Scenario: of a body's member `note`: a text that JSON writes in 1,048,576 bytes, a list of ones, each written `1.0`, whose canonical form is 1,048,575 bytes and whose text is almost twice as long, and a list that nests 128 deep; then a text one byte longer, a list one level deeper, and a list past both parts of the bound; and the first of these asked of a member that the body does not have.
///
/// Expected behavior:
/// - each within the bound gives none, and so does the member that is not there;
/// - each past it gives `/note`: the longer with "a value of at most 1048576 bytes, written in its canonical form" and `string`, and the two deeper with "a value that nests no deeper than 128" and `array`.
#[test]
fn a_value_past_its_bound_is_the_details_of_its_member() {
    let past = |member: &str, value: Value| {
        let body = json!({"note": value});
        value_past_its_bound(body.as_object().unwrap(), member)
            .map(|details| serde_json::to_value(details).unwrap())
    };
    let text = |bytes: usize| json!("a".repeat(bytes - 2));
    let nested = |depth: usize, inner: Value| (1..depth).fold(inner, |inner, _| json!([inner]));
    let ones = json!(vec![1.0; 524_287]);
    assert!(ones.to_string().len() > 2_000_000);

    for within in [text(1_048_576), ones, nested(128, json!([]))] {
        assert_eq!(past("note", within), None);
    }
    let larger = "a value of at most 1048576 bytes, written in its canonical form";
    let deeper = "a value that nests no deeper than 128";
    for (value, expected, found) in [
        (text(1_048_577), larger, "string"),
        (nested(129, json!([])), deeper, "array"),
        (nested(129, json!([text(1_048_577)])), deeper, "array"),
    ] {
        assert_eq!(
            past("note", value),
            Some(json!({"at": "/note", "expected": expected, "found": found}))
        );
    }
    assert_eq!(past("other", text(1_048_577)), None);
}

/// A body that its definition passes is given back whole, and read by a type that takes it; one that the type does not read is `internal_error`, a fault of the program's own, since the definition and the type state the body apart.
///
/// Scenario: the body `{"run": "r", "after": 2}` is held to `Ask`, then read as an object, and read as a whole number, which no object is.
///
/// Expected behavior:
/// - it passes, and is given back as it was;
/// - read as an object, it is that object; read as a whole number, it is `internal_error`.
#[test]
fn a_body_that_its_definition_passes_and_its_type_does_not_read_is_internal_error() {
    let ask = definition(&published(), "Ask");
    let body = json!({"run": "r", "after": 2});

    let passed = validated(ask.as_ref(), "ask", body.as_object().unwrap());
    assert_eq!(passed, Ok(body.clone()));
    assert_eq!(
        read_as::<Map<String, Value>>("ask", body.clone()),
        Ok(body.as_object().unwrap().clone())
    );
    assert_eq!(read_as::<u64>("ask", body), Err(Refusal::InternalError));
}

/// A call whose schema the validator does not read, or that names no definition of it, takes no body: each is `internal_error`, whatever the body holds.
///
/// Scenario: the validator of `Ask` is asked of a schema whose `Ask` refers to a definition that it does not hold, and the validator of `Tell` of the tests' schema, which has none; a body that `Ask` would pass is held to what each gives.
///
/// Expected behavior:
/// - neither gives a validator;
/// - the body is `internal_error` held to each.
#[test]
fn a_schema_that_the_validator_does_not_read_is_internal_error() {
    let unread = definition(
        &json!({"$defs": {"Ask": {"$ref": "#/$defs/Nowhere"}}}),
        "Ask",
    );
    let unnamed = definition(&published(), "Tell");
    let body = json!({"run": "r"});

    for (given, what) in [(unread, "unread"), (unnamed, "unnamed")] {
        assert!(given.is_none(), "{what}");
        assert_eq!(
            validated(given.as_ref(), "ask", body.as_object().unwrap()),
            Err(Refusal::InternalError),
            "{what}"
        );
    }
}
