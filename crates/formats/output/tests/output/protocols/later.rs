// SPDX-License-Identifier: Apache-2.0
//! Every file of a reply, a line or an event that the crate generates takes a later build's word wherever a reader reads a set of words that no page calls closed, and a later build's case in every sum but one whose cases leave no value for it: versions §2 says the first of a set and of a sum's tag, and the page of each other sum says it of its cases. The rule is held from the files, not from a list of the sets; `files` holds each the same as its committed copy.

use serde_json::{Map, Value, json};

use crate::schemas::{
    CALLS, complaints, is_later_case, is_later_word, referred_name, schema_at, with,
};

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

/// The sums whose cases leave no value for a later case, each by its file and its pointer: what `whoami` answers is told apart by the principal, the development identity's or another, and by whether `every_space` is there (principals §2.1, §6 item 4); a reason's sense, by whether `status` is there, which the API's reasons hold and the program's own do not (command line §7); what `runs read` gives, the reply of `read` whole or the record cut to what fits a line (command line §8), each of which reads past what a later build adds to it, so that a later build's record is one of the two; what `releases plan`, `releases deploy` and `releases deployment` give, the reply whole or cut to how many of its changes are of each `change` (command line §8), each of which reads past what a later build adds to it; and what `plan` answers, the changes or the refusal (API §7.2), each of which reads past what a later build adds to it, so that a later build's reply is one of the two.
const NO_LATER_CASE: [(&str, &str); 7] = [
    ("contracts/schemas/leaf.v1.json", "/$defs/ReasonSense"),
    ("contracts/schemas/plan.v1.json", "/$defs/PlanReply"),
    ("contracts/schemas/results.v1.json", "/$defs/DeployResult"),
    (
        "contracts/schemas/results.v1.json",
        "/$defs/DeploymentResult",
    ),
    ("contracts/schemas/results.v1.json", "/$defs/PlanResult"),
    ("contracts/schemas/results.v1.json", "/$defs/ReadResult"),
    ("contracts/schemas/whoami.v1.json", ""),
];

/// The word that a reader takes beside a set of texts.
fn later_text() -> Value {
    json!({
        "type": "string",
        "description": "A word that a later build adds to the set, which a reader takes as a name, and reads on (versions §2).",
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

/// Returns the definition of `definitions` that `case` refers to where it is a bare reference, with no members of its own, or `case` itself.
fn resolved<'a>(case: &'a Value, definitions: Option<&'a Map<String, Value>>) -> &'a Value {
    let name = (case.get("properties").is_none())
        .then(|| referred_name(case))
        .flatten();
    name.and_then(|name| definitions?.get(name)).unwrap_or(case)
}

/// Of a sum of two objects or more: whether it holds a later case. A case that is a bare reference is judged as the definition of `definitions` that it refers to. A sum whose cases are told apart by a member stated as a constant of another form than a text, as `ok` is `true` in one and `false` in another, leaves no value for a later case, and none is given. A constant that every case shares, as each event's `untrusted` is `true`, tells nothing apart, and exempts nothing.
fn sum(schema: &Value, definitions: Option<&Map<String, Value>>) -> Option<bool> {
    let cases = (schema.get("oneOf").or_else(|| schema.get("anyOf"))).and_then(Value::as_array)?;
    let cases: Vec<&Value> = (cases.iter())
        .map(|case| resolved(case, definitions))
        .collect();
    let objects = (cases.iter()).all(|case| case.get("properties").is_some_and(Value::is_object));
    let later = cases.last().is_some_and(|case| is_later_case(case));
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

/// Returns the pointer of each schema, from `at` down, that a reader reads otherwise than the rule says, with what is wrong: a reference to a set of `sets`, or a set stated in place, that takes no later word; a reference to a set that a page calls closed that takes one; and a sum with no later case, but at a pointer of `no_later_case`. A sum's case that is a bare reference is judged as the definition of `definitions` that it refers to, but at the file's root, whose cases are the file's definitions, each judged by its own, which no reader reads as a sum. A definition of `skipped`, and what a `not` or an `if` states, are not walked, and a definition that is a set is judged where it is read, not where it is stated.
fn faults(
    schema: &Value,
    at: &str,
    sets: &[String],
    skipped: &[&str],
    no_later_case: &[&str],
    definitions: &Map<String, Value>,
) -> Vec<String> {
    let mut found = Vec::new();
    match schema {
        Value::Object(object) => {
            let cases = object.get("anyOf").and_then(Value::as_array);
            if let Some([first, later]) = cases.map(Vec::as_slice)
                && is_later_word(later)
            {
                let referred = referred_name(first);
                if referred.is_some_and(|name| CLOSED.contains(&name)) {
                    found.push(format!("{at}: a closed set read open"));
                }
                return found;
            }
            let referred = referred_name(schema);
            if referred.is_some_and(|name| sets.iter().any(|set| set == name)) {
                found.push(format!("{at}: a set read closed"));
            }
            let definition = at.matches('/').count() == 2 && at.starts_with("/$defs/");
            if is_set(schema) && !definition {
                found.push(format!("{at}: a set read closed"));
            }
            let referred = (!at.is_empty()).then_some(definitions);
            if sum(schema, referred) == Some(false) && !no_later_case.contains(&at) {
                found.push(format!("{at}: a sum with no later case"));
            }
            for (keyword, member) in object {
                let named = |name: &&String| !skipped.contains(&name.as_str());
                if keyword == "$defs"
                    && let Value::Object(stated) = member
                {
                    for (name, definition) in stated.iter().filter(|(name, _)| named(name)) {
                        let at = format!("/$defs/{name}");
                        found.extend(faults(
                            definition,
                            &at,
                            sets,
                            skipped,
                            no_later_case,
                            definitions,
                        ));
                    }
                } else if !matches!(keyword.as_str(), "not" | "if") {
                    let at = format!("{at}/{keyword}");
                    found.extend(faults(
                        member,
                        &at,
                        sets,
                        skipped,
                        no_later_case,
                        definitions,
                    ));
                }
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                let at = format!("{at}/{index}");
                found.extend(faults(item, &at, sets, skipped, no_later_case, definitions));
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
    found
}

/// Returns each fault of `schema` by [`faults`]: the definitions of [`CLOSED`] and of `sent` are not walked, the sets that it reads are its definitions that are sets of words, but those of [`CLOSED`], and the sums at the pointers of `no_later_case` leave no value for a later case.
fn faults_of(schema: &Value, sent: &[&str], no_later_case: &[&str]) -> Vec<String> {
    let none = Map::new();
    let definitions = schema
        .get("$defs")
        .and_then(Value::as_object)
        .unwrap_or(&none);
    let sets: Vec<String> = (definitions.iter())
        .filter(|(name, definition)| is_set(definition) && !CLOSED.contains(&name.as_str()))
        .map(|(name, _)| name.clone())
        .collect();
    let skipped: Vec<&str> = CLOSED.iter().chain(sent).copied().collect();
    faults(schema, "", &sets, &skipped, no_later_case, definitions)
}

/// The two definitions that a planted sum of bare references refers to, a job and a timer, each under the tag `open`.
fn referred() -> [(&'static str, Value); 2] {
    [
        (
            "PlantedJob",
            json!({"properties": {"open": {"const": "job"}, "node": {"type": "string"}}}),
        ),
        (
            "PlantedTimer",
            json!({"properties": {"open": {"const": "timer"}, "name": {"type": "string"}}}),
        ),
    ]
}

/// Returns the definitions that the walk's test plants under `x`: those that the rule refuses, each with its fault, and those that it takes. A sum of bare references refers to the definitions of [`referred`].
fn plants() -> ([(Value, &'static str); 7], [Value; 7]) {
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
    let job_by_name = json!({"$ref": "#/$defs/PlantedJob"});
    let timer_by_name = json!({"$ref": "#/$defs/PlantedTimer"});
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
            json!({"oneOf": [job_by_name.clone(), timer_by_name.clone()]}),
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
        json!({"anyOf": [job, timer, later_open.clone()]}),
        json!({"anyOf": [job_by_name, timer_by_name, later_open]}),
        json!({"anyOf": [at, found, later_at]}),
        json!({"oneOf": [ok(true), ok(false)]}),
        json!({"$ref": "#/$defs/Code"}),
    ];
    (refused, taken)
}

/// Every file of a reply, a line or an event that the crate generates reads each set of words with a later word, but what a page calls closed, and gives each sum a later case, but one whose cases leave no value for it: every sum has something that tells its cases apart, and a later build may add a case under a value of it that this build does not state, as versions §2 says of a tag's word and the page of each other sum says of its cases.
///
/// Scenario: each file of a reply, a line or an event that the crate generates is walked; then the line's schema is planted, one at a time, with a definition that reads, under `x`, a set of words by reference and one stated in place, a sum under the tag `open`, the same whose cases share `untrusted: true`, a sum of two objects with no tag, and a sum under `open` whose cases are bare references to two definitions planted beside it, each once as the rule says and once otherwise, a sum told apart by `ok`, `true` or `false`, and a set that the page calls closed, `Code`, read with a later word.
///
/// Expected behavior:
/// - no file has a fault, and the line's codes and `answers` are each a `oneOf` of their words, seven and two;
/// - each planted schema that the rule refuses has one fault, at `x`: a set read with no later word, a sum under a tag, one whose cases share a constant, one with no tag and one of bare references with no later case, and a closed set read open;
/// - each planted schema that the rule takes has none, the sum told apart by `ok` among them, whose cases leave no value for a later case.
#[test]
fn each_reply_reads_a_later_word_and_a_later_case_and_nothing_else() {
    for &(path, sent) in REPLIES.iter().chain(&CALLS) {
        let schema = schema_at(path).unwrap();
        let no_later_case: Vec<&str> = (NO_LATER_CASE.iter())
            .filter(|(file, _)| *file == path)
            .map(|(_, at)| *at)
            .collect();
        assert_eq!(
            faults_of(&schema, sent, &no_later_case),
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
    let beside = (referred().into_iter()).fold(line, |schema, (name, definition)| {
        with(&schema, "/$defs", name, Some(definition))
    });
    let planted = |x: Value| {
        let definition = json!({"properties": {"x": x}});
        faults_of(
            &with(&beside, "/$defs", "Planted", Some(definition)),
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

/// Returns each schema in `schema` that reads an edition: an `anyOf` whose first case refers to `Edition`, beside the later word.
fn editions(schema: &Value) -> Vec<Value> {
    match schema {
        Value::Object(object) => {
            let first =
                (object.get("anyOf").and_then(Value::as_array)).and_then(|cases| cases.first());
            let reads =
                first.and_then(|first| first.get("$ref")) == Some(&json!("#/$defs/Edition"));
            let within = object.values().flat_map(editions);
            if reads {
                return std::iter::once(schema.clone()).chain(within).collect();
            }
            within.collect()
        }
        Value::Array(items) => items.iter().flat_map(editions).collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => Vec::new(),
    }
}

/// An edition that a later build adds is a whole number from 1, as versions §2 counts editions: each file that reads an edition takes 2, which this build does not carry, and refuses 0.
///
/// Scenario: a read, a record's parts and what a rehearsal gives are each walked for where they read an edition, and each such schema, with its file's definitions, is given 0, 1 and 2.
///
/// Expected behavior:
/// - each file reads an edition;
/// - 1 and 2 pass, and 0 is refused.
#[test]
fn a_later_edition_is_a_number_from_1() {
    for path in [
        "contracts/schemas/read.v1.json",
        "contracts/schemas/record.v1.json",
        "contracts/schemas/rehearsal.v1.json",
    ] {
        let schema = schema_at(path).unwrap();
        let read = editions(&schema);
        assert!(!read.is_empty(), "{path}");
        for mut edition in read {
            edition["$defs"] = schema["$defs"].clone();
            for number in [1, 2] {
                assert_eq!(
                    complaints(&edition, &json!(number)),
                    Ok(Vec::new()),
                    "{path}"
                );
            }
            assert_ne!(complaints(&edition, &json!(0)), Ok(Vec::new()), "{path}");
        }
    }
}
