// SPDX-License-Identifier: Apache-2.0
//! Law 17's suite over the Rust library: no secret's value leaves an attempt (foundations L17).
//!
//! Withholding finds a value as it was given, of four characters or more, and where values overlap in a text, all that they cover is withheld as one (worker §2). The suite holds that rule over generated values and bodies of `settle`, against the rule written here on its own. It also gives a kind's code values of every sort, which the code puts into what it gives back: a text, an item of a list and a key of its result, the text of a panic, and the message and the details of a failure of a stated type. What leaves is judged as a structure, each text and each key of it, as JSON writes some characters with an escape. A value that the library's own words hold already says nothing of withholding, and is not judged.

use kinegraph_sdk::{Failed, Job, Retryable, StatedFailure, effect};
use proptest::collection::{btree_map, vec};
use proptest::prelude::{Just, Strategy, any, prop_oneof};
use proptest::sample::select;
use proptest::test_runner::TestRunner;
use proptest::{prop_assert_eq, prop_assume};
use runs::Pointer;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::aids::given::Folder;
use crate::handed::handed;
use crate::shop::{ready, texts};

/// The stand-in that the page names.
const STAND_IN: &str = "[withheld]";

/// The fewest characters of a value that withholding finds.
const SHORTEST: usize = 4;

/// What a call is given: values, each of which a secret fills, and what to do with them.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Given {
    /// What to do with the values: give them back in a result, panic with them, or fail with them.
    mode: String,
    /// The values, each filled by a secret.
    #[schemars(transform = kinegraph_sdk::takes::secret)]
    values: Vec<Option<String>>,
}

/// What a handler gives back: a result, or the error type, the message and the details of a failure.
type Gives = Result<Value, (String, String, Map<String, Value>)>;

/// The details of a failure that says its values.
#[derive(Serialize, JsonSchema)]
struct Told {
    /// The first value.
    told: String,
}

/// The call failed, and says its values.
const LEAKED: StatedFailure<Told> =
    StatedFailure::new("shop.leaked", "The call failed, and says its values.");

/// Returns a text withheld by the page's rule, written on its own (worker §2): every character that a value of four characters or more covers, where it stands as it was given, is marked, and two neighbouring characters are joined where one place of a value covers both. Each run of joined marks is one stand-in; the rest is kept.
fn by_the_page(text: &str, values: &[String]) -> String {
    let characters: Vec<char> = text.chars().collect();
    let mut covered = vec![false; characters.len()];
    let mut joined = vec![false; characters.len()];
    for value in values {
        let value: Vec<char> = value.chars().collect();
        if value.len() < SHORTEST {
            continue;
        }
        for at in 0..=characters.len().saturating_sub(value.len()) {
            if characters.get(at..at + value.len()) == Some(&value[..]) {
                for inside in at..at + value.len() {
                    covered[inside] = true;
                    joined[inside] = joined[inside] || inside > at;
                }
            }
        }
    }
    let mut kept = String::new();
    for (at, character) in characters.iter().enumerate() {
        if !covered[at] {
            kept.push(*character);
        } else if !(at > 0 && covered[at - 1] && joined[at]) {
            kept.push_str(STAND_IN);
        }
    }
    kept
}

/// Returns a JSON value with each of its texts and keys withheld by the page's rule.
fn walked(value: &Value, values: &[String]) -> Value {
    match value {
        Value::String(text) => Value::String(by_the_page(text, values)),
        Value::Array(items) => {
            Value::Array(items.iter().map(|item| walked(item, values)).collect())
        }
        Value::Object(members) => Value::Object(
            members
                .iter()
                .map(|(key, member)| (by_the_page(key, values), walked(member, values)))
                .collect::<Map<_, _>>(),
        ),
        Value::Null | Value::Bool(_) | Value::Number(_) => value.clone(),
    }
}

/// Returns what an attempt settles with whose handler gives back the body given, its configuration's values filled by secrets that hold the values given. A failure is of an error type of its own, made for it.
fn attempted(folder: &Folder, values: &[String], gives: Gives) -> Value {
    let handler = move |_job: Job, _given: Given| {
        let gives = gives.clone();
        async move {
            gives.map_err(|(error_type, message, details)| {
                let error_type: &'static str = Box::leak(error_type.into_boxed_str());
                let stated: StatedFailure<Map<String, Value>> =
                    StatedFailure::new(error_type, "The call failed.");
                stated.failed_with(message, Retryable::No, &details)
            })
        }
    };
    let kind = effect("shop.leak@1", "Give back.", handler).example(
        Given {
            mode: "result".to_owned(),
            values: Vec::new(),
        },
        Value::Null,
    );
    let mut reads = Vec::new();
    for (index, value) in values.iter().enumerate() {
        let name = format!("value{index}");
        folder.holds(&name, value.as_bytes());
        reads.push((name, Pointer::root().key("values").index(index)));
    }
    let reads: Vec<(&str, Pointer)> = reads
        .iter()
        .map(|(name, at)| (name.as_str(), at.clone()))
        .collect();
    let config = json!({"mode": "result", "values": vec![Value::Null; values.len()]});
    serde_json::to_value(
        ready(kind.attempt(&handed("shop.leak@1", &config, &reads), Some(folder.path()))).unwrap(),
    )
    .unwrap()
}

/// What a value is made of: letters, and characters that JSON writes with an escape or that are outside ASCII.
const LETTERS: [char; 13] = [
    'a',
    'b',
    'c',
    'x',
    'y',
    'z',
    '"',
    '\\',
    '\t',
    '\u{0}',
    '\u{e9}',
    '\u{1f511}',
    ' ',
];

/// Returns values cut from one text, so that they overlap, touch and hold one another, and a result, or the error type, the message and the details of a failure, whose texts and keys are made of them, of the text and of other letters. At times the text repeats a short run of letters, so that a value cut from it overlaps itself where it stands twice.
fn secrets_and_bodies() -> impl Strategy<Value = (Vec<String>, Gives)> {
    let letter = select(&LETTERS[..]);
    // A run of one to three letters repeated to four to eight letters, so that a value cut from it stands in it again where it overlaps itself.
    let repeated = (vec(letter.clone(), 1..=3), 0..=4_usize).prop_map(|(run, more)| {
        let whole: Vec<char> = run.iter().copied().cycle().take(SHORTEST + more).collect();
        whole
    });
    prop_oneof![vec(letter.clone(), 4..=10), repeated]
        .prop_flat_map(move |whole| {
            let whole_text: String = whole.iter().collect();
            let cut = (0..=whole.len() - SHORTEST, SHORTEST..=whole.len()).prop_map(
                move |(from, length)| whole.iter().skip(from).take(length).collect::<String>(),
            );
            let short = vec(select(&LETTERS[..]), 1..=3)
                .prop_map(|letters| letters.into_iter().collect::<String>());
            let values = vec(prop_oneof![cut.clone(), cut, short], 1..=4);
            (Just(whole_text), values)
        })
        .prop_flat_map(|(whole, values)| {
            let mut pieces = values.clone();
            pieces.push(whole);
            let short = vec(select(&LETTERS[..]), 0..=3)
                .prop_map(|letters| letters.into_iter().collect::<String>());
            let piece = prop_oneof![select(pieces), select(values.clone()), short];
            let text = vec(piece, 1..=3).prop_map(|pieces| pieces.concat());
            let leaf = prop_oneof![
                text.clone().prop_map(Value::String),
                text.clone().prop_map(Value::String),
                any::<i32>().prop_map(Value::from),
                any::<bool>().prop_map(Value::Bool),
                Just(Value::Null),
            ];
            let keys = text.clone();
            let tree = leaf.prop_recursive(2, 6, 3, move |inner| {
                prop_oneof![
                    vec(inner.clone(), 0..=3).prop_map(Value::Array),
                    btree_map(keys.clone(), inner, 0..=3)
                        .prop_map(|members| Value::Object(members.into_iter().collect())),
                ]
            });
            let details = btree_map(text.clone(), tree.clone(), 0..=3)
                .prop_map(|members| members.into_iter().collect::<Map<_, _>>());
            let body = prop_oneof![
                tree.prop_map(Ok),
                (text.clone(), text, details).prop_map(|(error_type, message, details)| Err((
                    format!("shop.{error_type}"),
                    message,
                    details
                ))),
            ];
            (Just(values), body)
        })
}

/// Returns whether a value is one that its file gives as it is: not one line with its ending.
fn kept(value: &str) -> bool {
    !(value.matches('\n').count() == 1 && value.ends_with('\n'))
}

/// What leaves an attempt is its body of `settle` with every stretch that the values cover withheld as one, by the page's rule written on its own, in each field that the kind's code writes.
///
/// Scenario: 256 cases of values cut from one text, at times a text that repeats a short run of letters, so that one is a prefix, a suffix or the inside of another, two overlap, one overlaps itself, two touch and one stands more than once, each the value of a secret that an attempt reads, and a body of `settle`: a result, or a failure of an error type, a message and details, whose texts and keys at any depth are made of them and of other letters, which the handler gives back.
///
/// Expected behavior:
/// - the body's `result`, or its failure's error type, message and details, are as the page's rule withholds them: each stretch that overlapping values cover is one stand-in, and values that only touch are a stand-in each;
/// - the body's own keys and the failure's, and whether another attempt may mend it, are as they were;
/// - no value of four characters or more is left in any text or key of what the code wrote.
#[test]
fn withholding_is_the_pages_rule_over_any_body_of_settle() {
    let folder = Folder::new();
    TestRunner::default()
        .run(&secrets_and_bodies(), |(values, gives)| {
            let (expected, part) = match &gives {
                Ok(result) => (
                    json!({"protocol": 1, "key": "k1", "attempt": 1, "result": walked(result, &values)}),
                    "result",
                ),
                Err((error_type, message, details)) => (
                    json!({
                        "protocol": 1, "key": "k1", "attempt": 1,
                        "failure": {
                            "type": by_the_page(error_type, &values),
                            "message": by_the_page(message, &values),
                            "details": walked(&Value::Object(details.clone()), &values),
                            "retryable": false
                        }
                    }),
                    "failure",
                ),
            };

            let body = attempted(&folder, &values, gives);

            prop_assert_eq!(&body, &expected);
            let long: Vec<&String> = values.iter().filter(|value| value.chars().count() >= SHORTEST).collect();
            let left: Vec<String> = texts(&body[part]).into_iter().filter(|text| long.iter().any(|value| text.contains(value.as_str()))).collect();
            prop_assert_eq!(left, Vec::<String>::new());
            Ok(())
        })
        .unwrap();
}

/// Puts its values where the mode says: in its result as a text, an item of a list and a key; in a panic; or in a failure of a stated type, in its message and its details.
async fn leaks(_job: Job, given: Given) -> Result<Value, Failed> {
    let value = given.values.first().cloned().flatten().unwrap_or_default();
    match given.mode.as_str() {
        "panic" => std::panic::panic_any(format!("refused {value}")),
        "stated" => Err(LEAKED.failed_with(
            format!("leaked {value}"),
            Retryable::No,
            &Told { told: value },
        )),
        _ => Ok(
            json!({"said": format!("the key {value}."), "lines": ["k", value], "by": {value.clone(): "k"}}),
        ),
    }
}

/// Returns what an attempt in the mode given settles with, its first value's file holding the value given.
fn leaked(folder: &Folder, mode: &str, value: &str) -> Value {
    let kind = effect("shop.leak@1", "Give back.", leaks)
        .example(
            Given {
                mode: "result".to_owned(),
                values: Vec::new(),
            },
            Value::Null,
        )
        .failure(&LEAKED);
    folder.holds("value0", value.as_bytes());
    let config = json!({"mode": mode, "values": [null]});
    let job = handed(
        "shop.leak@1",
        &config,
        &[("value0", Pointer::root().key("values").index(0))],
    );
    serde_json::to_value(ready(kind.attempt(&job, Some(folder.path()))).unwrap()).unwrap()
}

/// What an attempt settles with holds no value of four characters or more of a secret that it was given, wherever the code put it.
///
/// Scenario: 256 cases of a kind's code given a value of every sort, any text, a text too short to be withheld, a text of the characters that JSON escapes or that are outside ASCII, or the text of a JSON string, which it puts in its result, in a panic, or in a failure of a stated type.
///
/// Expected behavior:
/// - no text and no key of the body holds the value, where it is four characters or more;
/// - where it is shorter, it is left as it was.
#[test]
fn no_value_of_four_characters_or_more_leaves_an_attempt() {
    let folder = Folder::new();
    let escaped = vec(
        select(
            &[
                '"',
                '\\',
                '\n',
                '\r',
                '\t',
                '\u{0}',
                '\u{1f}',
                '\u{7f}',
                '\u{e9}',
                '\u{2028}',
                '\u{1f511}',
                ' ',
            ][..],
        ),
        4..=12,
    )
    .prop_map(|letters| letters.into_iter().collect::<String>());
    let values = prop_oneof![
        "(?s).{4,24}",
        "(?s).{1,3}",
        escaped,
        "(?s).{2,12}".prop_map(|text| serde_json::to_string(&text).unwrap_or_default()),
    ]
    .prop_filter("a value that its file gives as it is", |value| kept(value));
    let modes = select(&["result", "panic", "stated"][..]);
    TestRunner::default()
        .run(&(values, modes), |(value, mode)| {
            let held = texts(&leaked(
                &folder,
                mode,
                "\u{e0041}\u{e0042}\u{e0043}\u{e0044}",
            ));
            prop_assume!(!held.iter().any(|text| text.contains(&value)));

            let body = leaked(&folder, mode, &value);

            let found: Vec<String> = texts(&body)
                .into_iter()
                .filter(|text| text.contains(&value))
                .collect();
            if value.chars().count() >= SHORTEST {
                prop_assert_eq!(found, Vec::<String>::new());
            } else {
                prop_assert_eq!(found.is_empty(), false);
            }
            Ok(())
        })
        .unwrap();
}

/// Withholding reads the body's `result` and `failure` alone: the job's key and the attempt's number are as they were, though a value stands in them.
///
/// Scenario: a job whose key is `order-1234` is handed to a kind whose code gives back a secret's value that is the key itself.
///
/// Expected behavior:
/// - the body's `key` is `order-1234`, and its `attempt` is 1;
/// - its `result` holds a stand-in where the value stood.
#[test]
fn the_body_beside_its_result_is_as_it_was() {
    let folder = Folder::new();
    folder.holds("value0", b"order-1234");
    let kind = effect("shop.leak@1", "Give back.", leaks).example(
        Given {
            mode: "result".to_owned(),
            values: Vec::new(),
        },
        Value::Null,
    );
    let mut job = handed(
        "shop.leak@1",
        &json!({"mode": "result", "values": [null]}),
        &[("value0", Pointer::root().key("values").index(0))],
    );
    job.key = runs::JobKey("order-1234".to_owned());

    let body =
        serde_json::to_value(ready(kind.attempt(&job, Some(folder.path()))).unwrap()).unwrap();

    assert_eq!(
        (&body["key"], &body["attempt"]),
        (&json!("order-1234"), &json!(1))
    );
    assert_eq!(body["result"]["said"], "the key [withheld].");
}
