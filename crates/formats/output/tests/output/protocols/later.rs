// SPDX-License-Identifier: Apache-2.0
//! Every file of a reply, a line or an event that the crate generates takes a later build's word wherever a reader reads a set of words, and a later build's case in every sum under a tag, and stands as its types give it elsewhere (versions §2; command line §3 item 3). The rule is held from the files, not from a list of the sets; `files` holds each the same as its committed copy.

use serde_json::{Value, json};

use crate::schemas::{schema_at, with};

/// The files of a reply, a line or an event, each with the definitions of what a client sends beside it, which stay as they are (API §1).
const REPLIES: [(&str, &[&str]); 12] = [
    ("contracts/schemas/describe.v1.json", &[]),
    ("contracts/schemas/doctor.v1.json", &[]),
    ("contracts/schemas/leaf.v1.json", &[]),
    ("contracts/schemas/line.v1.json", &[]),
    ("contracts/schemas/problem.v1.json", &[]),
    ("contracts/schemas/reasons.v1.json", &[]),
    ("contracts/schemas/read.v1.json", &["Read"]),
    ("contracts/schemas/record.v1.json", &[]),
    ("contracts/schemas/rehearsal.v1.json", &[]),
    ("contracts/schemas/results.v1.json", &[]),
    ("contracts/schemas/start.v1.json", &["Start"]),
    ("contracts/schemas/whoami.v1.json", &[]),
];

/// The definitions that a page calls closed: the seven codes and the two values of `answers` (command line §2, §3 item 4), the classes of the reasons (API §4) and what a leaf does (command line §7).
const CLOSED: [&str; 4] = ["Code", "Answers", "Class", "Effect"];

/// The description of the case that a sum under a tag takes of a later build.
const LATER_CASE: &str = "Of a case that a later build adds: the members that every case holds.";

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

/// Returns whether `schema` is a sum's later case.
fn is_later_case(schema: &Value) -> bool {
    schema.get("description") == Some(&json!(LATER_CASE))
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

/// Of a sum of two objects or more: whether it is under a tag, a member that every case of this build states as one text, and whether it holds a later case. A sum whose cases state a member as a constant of another form, as `ok` is `true` or `false`, is neither, and none is given.
fn sum(schema: &Value) -> Option<(bool, bool)> {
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
    let constant = |test: fn(&Value) -> bool| {
        members.iter().any(|name| {
            (known.iter())
                .all(|case| (case.pointer(&format!("/properties/{name}/const"))).is_some_and(test))
        })
    };
    let tagged = constant(Value::is_string);
    (objects && known.len() > 1 && (tagged || !constant(|_| true))).then_some((tagged, later))
}

/// Returns the pointer of each schema, from `at` down, that a reader reads otherwise than the rule says, with what is wrong: a reference to a set of `sets`, or a set stated in place, that takes no later word; a sum under a tag with no later case; and a sum with no tag with one. A definition of `skipped`, and what a `not` or an `if` states, are not walked, and a definition that is a set is judged where it is read, not where it is stated.
fn faults(schema: &Value, at: &str, sets: &[String], skipped: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    match schema {
        Value::Object(object) => {
            let cases = object.get("anyOf").and_then(Value::as_array);
            if cases
                .is_some_and(|cases| matches!(cases.as_slice(), [_, later] if is_later_word(later)))
            {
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
            match sum(schema) {
                Some((true, false)) => {
                    found.push(format!("{at}: a sum under a tag with no later case"));
                }
                Some((false, true)) => {
                    found.push(format!("{at}: a sum with no tag with a later case"));
                }
                Some((true, true) | (false, false)) | None => {}
            }
            for (keyword, member) in object {
                let named = |name: &&String| !skipped.contains(&name.as_str());
                if keyword == "$defs"
                    && let Value::Object(definitions) = member
                {
                    for (name, definition) in definitions.iter().filter(|(name, _)| named(name)) {
                        found.extend(faults(definition, &format!("/$defs/{name}"), sets, skipped));
                    }
                } else if !matches!(keyword.as_str(), "not" | "if") {
                    found.extend(faults(member, &format!("{at}/{keyword}"), sets, skipped));
                }
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                found.extend(faults(item, &format!("{at}/{index}"), sets, skipped));
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
    found
}

/// Returns each fault of `schema` by [`faults`]: the definitions of [`CLOSED`] and of `sent` are not walked, and the sets that it reads are its definitions that are sets of words, but those of [`CLOSED`].
fn faults_of(schema: &Value, sent: &[&str]) -> Vec<String> {
    let definitions = schema.get("$defs").and_then(Value::as_object);
    let sets: Vec<String> = (definitions.into_iter().flatten())
        .filter(|(name, definition)| is_set(definition) && !CLOSED.contains(&name.as_str()))
        .map(|(name, _)| name.clone())
        .collect();
    let skipped: Vec<&str> = CLOSED.iter().chain(sent).copied().collect();
    faults(schema, "", &sets, &skipped)
}

/// Every file of a reply, a line or an event that the crate generates reads each set of words with a later word, and each sum under a tag with a later case, but what a page calls closed; and a sum with no tag stands as its types give it, with no later case, since it has no word that a later build could add, and a case of a new shape in it is a field given another type, which raises the version (command line §3 item 3).
///
/// Scenario: each file of a reply, a line or an event that the crate generates is walked; then the line's schema is planted, one at a time, with a definition that reads, under `x`, a set of words by reference and one stated in place, a sum under the tag `open` and a sum of two objects with no tag, each once as the rule says and once otherwise.
///
/// Expected behavior:
/// - no file has a fault, and the line's codes and `answers` are each a `oneOf` of their words, seven and two;
/// - each planted schema that the rule refuses has one fault, at `x`: a set read with no later word, a sum under a tag with no later case, and a sum with no tag with a later case;
/// - each planted schema that the rule takes has none.
#[test]
fn each_reply_reads_a_later_word_and_a_later_tag_s_case_and_nothing_else() {
    for (path, sent) in REPLIES {
        let schema = schema_at(path).unwrap();
        assert_eq!(faults_of(&schema, sent), Vec::<String>::new(), "{path}");
    }
    let line = schema_at("contracts/schemas/line.v1.json").unwrap();
    let count = |name: &str| {
        (line.pointer(&format!("/$defs/{name}/oneOf")))
            .and_then(Value::as_array)
            .map(Vec::len)
    };
    assert_eq!((count("Code"), count("Answers")), (Some(7), Some(2)));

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
        "description": LATER_CASE,
    });
    let at = json!({"properties": {"at": {}}});
    let found = json!({"properties": {"found": {}}});
    let later_any = json!({"properties": {}, "description": LATER_CASE});
    let refused = [
        (status.clone(), "a set read closed"),
        (numbers.clone(), "a set read closed"),
        (
            json!({"anyOf": [job.clone(), timer.clone()]}),
            "a sum under a tag with no later case",
        ),
        (
            json!({"anyOf": [at.clone(), found.clone(), later_any]}),
            "a sum with no tag with a later case",
        ),
    ];
    let taken = [
        json!({"anyOf": [status, later_text()]}),
        json!({"anyOf": [numbers, later_number]}),
        json!({"anyOf": [job, timer, later_open]}),
        json!({"anyOf": [at, found]}),
    ];

    let planted = |x: Value| {
        let definition = json!({"properties": {"x": x}});
        faults_of(&with(&line, "/$defs", "Planted", Some(definition)), &[])
    };
    for (x, fault) in refused {
        let expected = [format!("/$defs/Planted/properties/x: {fault}")];
        assert_eq!(planted(x.clone()), expected, "{x}");
    }
    for x in taken {
        assert_eq!(planted(x.clone()), Vec::<String>::new(), "{x}");
    }
}
