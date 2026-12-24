// SPDX-License-Identifier: Apache-2.0
//! Every file of a reply, a line or an event that the crate generates takes a later build's word wherever a reader reads a set of words that no page calls closed, and a later build's case in every sum but one whose cases leave no value for it: versions §2 says the first of a set and of a sum's tag, and the page of each other sum says it of its cases. The rule is held from the files, not from a list of the sets; `files` holds each the same as its committed copy.

use serde_json::{Value, json};

use crate::schemas::{CALLS, is_later_case, schema_at, with};

/// The files of a reply, a line or an event but those of [`CALLS`], none of which holds what a client sends (API §1).
const REPLIES: [(&str, &[&str]); 10] = [
    ("contracts/schemas/describe.v1.json", &[]),
    ("contracts/schemas/doctor.v1.json", &[]),
    ("contracts/schemas/leaf.v1.json", &[]),
    ("contracts/schemas/line.v1.json", &[]),
    ("contracts/schemas/problem.v1.json", &[]),
    ("contracts/schemas/reasons.v1.json", &[]),
    ("contracts/schemas/record.v1.json", &[]),
    ("contracts/schemas/rehearsal.v1.json", &[]),
    ("contracts/schemas/results.v1.json", &[]),
    ("contracts/schemas/whoami.v1.json", &[]),
];

/// The definitions that a page calls closed: the seven codes and the two values of `answers` (command line §2, §3 item 4), the classes of the reasons (API §4) and what a leaf does (command line §7).
const CLOSED: [&str; 4] = ["Code", "Answers", "Class", "Effect"];

/// The sums whose cases leave no value for a later case, each by its file and its pointer: what `whoami` answers is told apart by the principal, the development identity's or another, and by whether `every_space` is there (principals §2.1, §6 item 4).
const WHOLE: [(&str, &str); 1] = [("contracts/schemas/whoami.v1.json", "")];

/// The word that a reader takes beside a set of texts.
fn later_text() -> Value {
    json!({
        "type": "string",
        "description": "A word that a later build adds to the set, which a reader takes as a name, and reads on (versions §2).",
    })
}

/// Returns whether `schema` is the later word that a reader takes beside a set: a text's or a whole number's.
fn is_later_word(schema: &Value) -> bool {
    (schema.get("description").and_then(Value::as_str)).is_some_and(|said| {
        said.starts_with("A word that a later build adds to the set")
            || said.starts_with("A number that a later build adds to the set")
    })
}

/// Returns whether `schema` states a set of words: an `enum` of texts or of whole numbers, or a `oneOf` or an `anyOf` whose cases are each one.
fn is_set(schema: &Value) -> bool {
    let word = |value: &Value| value.is_string() || value.is_u64();
    let cases = (schema.get("oneOf").or_else(|| schema.get("anyOf"))).and_then(Value::as_array);
    if let Some(cases) = cases {
        return (cases.iter()).all(|case| case.get("const").is_some_and(word));
    }
    (schema.get("enum").and_then(Value::as_array)).is_some_and(|words| words.iter().all(word))
}

/// Of a sum of two objects or more: whether it holds a later case. A sum whose cases are told apart by a member stated as a constant of another form than a text, as `ok` is `true` in one and `false` in another, leaves no value for a later case, and none is given. A constant that every case shares, as each event's `untrusted` is `true`, tells nothing apart, and exempts nothing.
fn sum(schema: &Value) -> Option<bool> {
    let cases = (schema.get("oneOf").or_else(|| schema.get("anyOf"))).and_then(Value::as_array)?;
    let objects = (cases.iter()).all(|case| case.get("properties").is_some_and(Value::is_object));
    let later = cases.last().is_some_and(is_later_case);
    let known = match cases.split_last() {
        Some((_, known)) if later => known,
        Some(_) | None => cases.as_slice(),
    };
    let members = (known.first())
        .and_then(|case| case.get("properties"))
        .and_then(Value::as_object)
        .map_or_default(|members| members.keys().cloned().collect::<Vec<_>>());
    let told_by_other_constant = members.iter().any(|name| {
        let constants: Option<Vec<&Value>> = (known.iter())
            .map(|case| case.pointer(&format!("/properties/{name}/const")))
            .collect();
        constants.is_some_and(|constants| {
            let differ = constants.windows(2).any(|pair| pair[0] != pair[1]);
            differ && constants.iter().all(|value| !value.is_string())
        })
    });
    (objects && known.len() > 1 && !told_by_other_constant).then_some(later)
}

/// Returns the pointer of each schema, from `at` down, that a reader reads otherwise than the rule says, with what is wrong: a reference to a set of `sets`, or a set stated in place, that takes no later word; a reference to a set that a page calls closed that takes one; and a sum with no later case, but at a pointer of `whole`. A definition of `skipped`, and what a `not` or an `if` states, are not walked, and a definition that is a set is judged where it is read, not where it is stated.
fn faults(
    schema: &Value,
    at: &str,
    sets: &[String],
    skipped: &[&str],
    whole: &[&str],
) -> Vec<String> {
    let mut found = Vec::new();
    match schema {
        Value::Object(object) => {
            let cases = object.get("anyOf").and_then(Value::as_array);
            if let Some([first, later]) = cases.map(Vec::as_slice)
                && is_later_word(later)
            {
                let referred = (first.get("$ref").and_then(Value::as_str))
                    .and_then(|to| to.strip_prefix("#/$defs/"));
                if referred.is_some_and(|name| CLOSED.contains(&name)) {
                    found.push(format!("{at}: a closed set read open"));
                }
                return found;
            }
            let referred = (object.get("$ref").and_then(Value::as_str))
                .and_then(|to| to.strip_prefix("#/$defs/"));
            if referred.is_some_and(|name| sets.iter().any(|set| set == name)) {
                found.push(format!("{at}: a set read closed"));
            }
            let definition = at.matches('/').count() == 2 && at.starts_with("/$defs/");
            if is_set(schema) && !definition {
                found.push(format!("{at}: a set read closed"));
            }
            if sum(schema) == Some(false) && !whole.contains(&at) {
                found.push(format!("{at}: a sum with no later case"));
            }
            for (keyword, member) in object {
                let named = |name: &&String| !skipped.contains(&name.as_str());
                if keyword == "$defs"
                    && let Value::Object(definitions) = member
                {
                    for (name, definition) in definitions.iter().filter(|(name, _)| named(name)) {
                        let at = format!("/$defs/{name}");
                        found.extend(faults(definition, &at, sets, skipped, whole));
                    }
                } else if !matches!(keyword.as_str(), "not" | "if") {
                    let at = format!("{at}/{keyword}");
                    found.extend(faults(member, &at, sets, skipped, whole));
                }
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                found.extend(faults(item, &format!("{at}/{index}"), sets, skipped, whole));
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
    found
}

/// Returns each fault of `schema` by [`faults`]: the definitions of [`CLOSED`] and of `sent` are not walked, the sets that it reads are its definitions that are sets of words, but those of [`CLOSED`], and the sums at the pointers of `whole` leave no value for a later case.
fn faults_of(schema: &Value, sent: &[&str], whole: &[&str]) -> Vec<String> {
    let definitions = schema.get("$defs").and_then(Value::as_object);
    let sets: Vec<String> = (definitions.into_iter().flatten())
        .filter(|(name, definition)| is_set(definition) && !CLOSED.contains(&name.as_str()))
        .map(|(name, _)| name.clone())
        .collect();
    let skipped: Vec<&str> = CLOSED.iter().chain(sent).copied().collect();
    faults(schema, "", &sets, &skipped, whole)
}

/// Returns the definitions that the walk's test plants under `x`: those that the rule refuses, each with its fault, and those that it takes.
fn plants() -> ([(Value, &'static str); 6], [Value; 6]) {
    let status = json!({"$ref": "#/$defs/Status"});
    let numbers = json!({"enum": [1, 2]});
    let later_number = json!({
        "type": "integer",
        "minimum": 0,
        "description": "A number that a later build adds to the set, which a reader takes as a name, and reads on (versions §2).",
    });
    let job = json!({"properties": {"open": {"const": "job"}, "node": {"type": "string"}}});
    let timer = json!({"properties": {"open": {"const": "timer"}, "name": {"type": "string"}}});
    let later_open = json!({
        "properties": {"open": {"type": "string", "not": {"enum": ["job", "timer"]}}},
        "required": ["open"],
        "description": "Of a case that a later build adds: the members that every case holds.",
    });
    let shared =
        |tag: &str| json!({"properties": {"open": {"const": tag}, "untrusted": {"const": true}}});
    let ok = |told: bool| json!({"properties": {"ok": {"const": told}}});
    let at = json!({"properties": {"at": {"const": "/a"}}});
    let found = json!({"properties": {"at": {"const": "/b"}}});
    let later_at = json!({
        "properties": {"at": {"not": {"enum": ["/a", "/b"]}}},
        "description": "Of a case that a later build adds: one of another `at`.",
    });
    let refused = [
        (status.clone(), "a set read closed"),
        (numbers.clone(), "a set read closed"),
        (
            json!({"anyOf": [job.clone(), timer.clone()]}),
            "a sum with no later case",
        ),
        (
            json!({"anyOf": [shared("job"), shared("timer")]}),
            "a sum with no later case",
        ),
        (
            json!({"anyOf": [at.clone(), found.clone()]}),
            "a sum with no later case",
        ),
        (
            json!({"anyOf": [{"$ref": "#/$defs/Code"}, later_text()]}),
            "a closed set read open",
        ),
    ];
    let taken = [
        json!({"anyOf": [status, later_text()]}),
        json!({"anyOf": [numbers, later_number]}),
        json!({"anyOf": [job, timer, later_open]}),
        json!({"anyOf": [at, found, later_at]}),
        json!({"oneOf": [ok(true), ok(false)]}),
        json!({"$ref": "#/$defs/Code"}),
    ];
    (refused, taken)
}

/// Every file of a reply, a line or an event that the crate generates reads each set of words with a later word, but what a page calls closed, and gives each sum a later case, but one whose cases leave no value for it: every sum has something that tells its cases apart, and a later build may add a case under a value of it that this build does not state, as versions §2 says of a tag's word and the page of each other sum says of its cases.
///
/// Scenario: each file of a reply, a line or an event that the crate generates is walked; then the line's schema is planted, one at a time, with a definition that reads, under `x`, a set of words by reference and one stated in place, a sum under the tag `open`, the same whose cases share `untrusted: true`, and a sum of two objects with no tag, each once as the rule says and once otherwise, a sum told apart by `ok`, `true` or `false`, and a set that the page calls closed, `Code`, read with a later word.
///
/// Expected behavior:
/// - no file has a fault, and the line's codes and `answers` are each a `oneOf` of their words, seven and two;
/// - each planted schema that the rule refuses has one fault, at `x`: a set read with no later word, a sum under a tag, one whose cases share a constant and one with no tag with no later case, and a closed set read open;
/// - each planted schema that the rule takes has none, the sum told apart by `ok` among them, whose cases leave no value for a later case.
#[test]
fn each_reply_reads_a_later_word_and_a_later_case_and_nothing_else() {
    for &(path, sent) in REPLIES.iter().chain(&CALLS) {
        let schema = schema_at(path).unwrap();
        let whole: Vec<&str> = (WHOLE.iter())
            .filter(|(file, _)| *file == path)
            .map(|(_, at)| *at)
            .collect();
        assert_eq!(
            faults_of(&schema, sent, &whole),
            Vec::<String>::new(),
            "{path}"
        );
    }
    let line = schema_at("contracts/schemas/line.v1.json").unwrap();
    let count = |name: &str| {
        (line.pointer(&format!("/$defs/{name}/oneOf")))
            .and_then(Value::as_array)
            .map(Vec::len)
    };
    assert_eq!((count("Code"), count("Answers")), (Some(7), Some(2)));

    let (refused, taken) = plants();
    let planted = |x: Value| {
        let definition = json!({"properties": {"x": x}});
        faults_of(
            &with(&line, "/$defs", "Planted", Some(definition)),
            &[],
            &[],
        )
    };
    for (x, fault) in refused {
        let expected = [format!("/$defs/Planted/properties/x: {fault}")];
        assert_eq!(planted(x.clone()), expected, "{x}");
    }
    for x in taken {
        assert_eq!(planted(x.clone()), Vec::<String>::new(), "{x}");
    }
}
