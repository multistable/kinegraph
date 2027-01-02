// SPDX-License-Identifier: Apache-2.0
//! Item 1 of scenario §6: a scenario's file read as the check reads one, held to the scenario's published schema, and read by its type, with what a scenario's message may hold.

use found::Found;
use kinegraph_rehearsal::{NotRead, read};
use kinegraph_rehearsals::{ScenarioRefusal, StandIn, Unfit};
use kinegraph_runs::{Receipt, Violation};
use machine::past_the_bound;
use serde_json::{Value, json};

use crate::instant_texts::{GIVEN, GIVEN_REFUSED_FOR_CALENDAR};
use crate::rehearsal_values as values;
use crate::{pointer, scenario};

/// The scenario page.
const PAGE: &str = include_str!("../../../../../../../../docs/spec/scenario.md");

/// Returns the example of §1, the page's first JSON block after its heading.
#[cfg(test)]
fn example() -> Value {
    let (_, section) = PAGE.split_once("## 1. The file").unwrap();
    let (_, block) = section.split_once("```json\n").unwrap();
    let (example, _) = block.split_once("```").unwrap();
    serde_json::from_str(example).unwrap()
}

/// Returns what reading `scenario`, written as JSON, refuses it for; none where it is read.
#[cfg(test)]
fn refused(scenario: &Value) -> Option<ScenarioRefusal> {
    match read(&scenario.to_string()) {
        Ok(_) => None,
        Err(NotRead::Refused(refusal)) => Some(refusal),
        Err(NotRead::Fault(fault)) => panic!("a fault of the program's own: {fault:?}"),
    }
}

/// Returns the refusal of one thing.
#[cfg(test)]
fn one(unfit: Unfit) -> ScenarioRefusal {
    ScenarioRefusal {
        reasons: vec![unfit],
    }
}

/// The reader reads the formats' scenarios, §1's example and each given instant as they are written.
///
/// Scenario: the formats' scenario with only what it needs and the one that gives every field are written as JSON and read; so is §1's example; and the scenario of §1's example with each given instant of the runs formats' list at `at`, and with its version written `1.0`.
///
/// Expected behavior:
/// - the two values are read back as themselves;
/// - the example is read, with the page's name, document and event, and what it writes is read back as itself;
/// - each given instant is read as the instant that the list writes beside it;
/// - the version written `1.0` is read as `1`, as the schema takes it. The file is parsed as the check parses one, which makes `1.0` the whole number `1` before the type reads it, so the type's own reading of `1.0` is held in the formats' tests.
///
/// Of what the schema takes, one value is known that the type does not read: a day that the calendar lacks, which the reader refuses as `malformed` before the type reads it (`a_day_that_the_calendar_lacks_is_malformed_at_at`).
#[test]
fn the_formats_scenarios_and_the_page_s_example_are_read_as_they_are_written() {
    for written in [values::bare_scenario(), values::whole_scenario()] {
        let text = serde_json::to_string(&written).unwrap();
        assert_eq!(read(&text), Ok(written));
    }
    let example = example();
    let read_back = read(&example.to_string()).unwrap();
    assert_eq!(
        (read_back.name.0.as_str(), read_back.document.as_str()),
        ("an order that nobody picks is refunded", "../returns.json")
    );
    assert_eq!(read_back.event.as_ref(), example.get("event"));
    let written = serde_json::to_string(&read_back).unwrap();
    assert_eq!(read(&written).as_ref(), Ok(&read_back));
    for (given, engine_s) in GIVEN {
        let mut at = example.clone();
        at["at"] = json!(given);
        let given_at = read(&at.to_string()).unwrap().at;
        assert_eq!(
            given_at.map(|at| at.to_string()),
            Some(engine_s.to_owned()),
            "{given}"
        );
    }
    let mut version = example.clone();
    version["scenario"] = json!(1.0);
    assert_eq!(read(&version.to_string()), Ok(read_back));
}

/// An event, or an emission's payload, that is written `null` is held as the null, and one that is left out is none (types §2.6).
///
/// Scenario: a scenario is read with `event` written `null` and with it left out; and with a stand-in that emits once with `payload` written `null`, and once with it left out.
///
/// Expected behavior:
/// - the event written `null` is the null, and the one left out is none;
/// - the payload written `null` is the null, and the one left out is none.
#[test]
fn an_event_or_a_payload_written_null_is_held_as_the_null() {
    let null = read(&scenario(&json!({"event": null})).to_string()).unwrap();
    assert_eq!(null.event, Some(Value::Null));
    let left_out = read(&scenario(&json!({})).to_string()).unwrap();
    assert_eq!(left_out.event, None);
    let emits = scenario(&json!({"stand_ins": {"pick": {"emits": [
        {"port": "expired", "payload": null},
        {"port": "expired"}
    ]}}}));
    let stand_ins = read(&emits.to_string()).unwrap().stand_ins.unwrap();
    let Some(StandIn::Emits { emits }) = stand_ins.values().next() else {
        panic!("the stand-in is read as an emission's");
    };
    let payloads: Vec<Option<Value>> = emits
        .iter()
        .map(|emitted| emitted.payload.clone())
        .collect();
    assert_eq!(payloads, [Some(Value::Null), None]);
}

/// A file from which no value can be read is refused with the check's findings of it, as the check parses a file (§1, bounds §1).
///
/// Scenario: three texts are read: one that is not JSON, one whose object names `name` twice, and one that nests 300 lists deep, deeper than a file may.
///
/// Expected behavior:
/// - each is refused with `file_refused` alone, holding the check's findings of the text, each by its place.
#[test]
fn a_file_from_which_no_value_can_be_read_is_refused_with_the_check_s_findings() {
    let deep = format!("{}{}", "[".repeat(300), "]".repeat(300));
    let texts = [
        "{\"scenario\": 1,".to_owned(),
        r#"{"scenario": 1, "name": "a", "name": "b", "document": "returns.json"}"#.to_owned(),
        deep,
    ];
    for text in texts {
        let findings = check::parse(&text, None).unwrap_err();
        assert_eq!(
            read(&text),
            Err(NotRead::Refused(ScenarioRefusal {
                reasons: vec![Unfit::FileRefused { findings }]
            })),
            "{text}"
        );
    }
}

/// A scenario that is not the object that §1 states, or whose field holds what the page does not allow, is refused with the one violation that describes it, the validator's first (types §2.5).
///
/// Scenario: the scenario is read with a member that the page does not name, with the version 2, with no `document`, and with a stand-in whose answer holds both `output` and `error`.
///
/// Expected behavior:
/// - each is refused with `malformed` alone;
/// - the member is refused at its place, as no key of that name, found a number;
/// - the version at `/scenario`, as the value 1, found a number;
/// - the missing `document` at `/document`, as a key that is required, found nothing;
/// - the stand-in at `/stand_ins/refund`, as a value that a schema of "anyOf" takes, found an object.
#[test]
fn a_scenario_that_does_not_pass_its_schema_is_refused_with_its_first_violation() {
    let violation = |at: &str, expected: &str, found: Found| {
        Some(one(Unfit::Malformed {
            violation: Violation {
                at: pointer(at),
                expected: expected.to_owned(),
                found,
            },
        }))
    };
    assert_eq!(
        refused(&scenario(&json!({"extra": 1}))),
        violation("/extra", "no key of this name", Found::Number)
    );
    assert_eq!(
        refused(&scenario(&json!({"scenario": 2}))),
        violation("/scenario", "the value 1", Found::Number)
    );
    let mut no_document = scenario(&json!({}));
    no_document.as_object_mut().unwrap().remove("document");
    assert_eq!(
        refused(&no_document),
        violation("/document", "this key, which is required", Found::Missing)
    );
    let both = scenario(&json!({"stand_ins": {"refund": {"output": {}, "error": {}}}}));
    assert_eq!(
        refused(&both),
        violation(
            "/stand_ins/refund",
            "a value that a schema of \"anyOf\" takes",
            Found::Object
        )
    );
}

/// An expected receipt is one of the six that foundations §2.5 names, and a text that is none of them is refused where it stands, as an expected status that is none of the four is (scenario §5).
///
/// Scenario: the scenario is read with an expected receipt of each of the six names; with a receipt `delivered`, and with `Sent`; and with the expected status `pending`.
///
/// Expected behavior:
/// - each of the six is read as the receipt of its name;
/// - each other is refused with `malformed` alone, at its own place, as a value that exactly one schema of "oneOf" takes, found a string.
#[test]
fn an_expected_receipt_is_one_of_the_six_names() {
    let expecting = |receipt: &str| {
        scenario(&json!({"expect": {"receipts": [{"edge": "tell_desk", "receipt": receipt}]}}))
    };
    for (name, receipt) in [
        ("sent", Receipt::Sent),
        ("guard_false", Receipt::GuardFalse),
        ("guard_failed", Receipt::GuardFailed),
        ("payload_failed", Receipt::PayloadFailed),
        ("not_live", Receipt::NotLive),
        ("send_failed", Receipt::SendFailed),
    ] {
        let receipts = (read(&expecting(name).to_string()).unwrap().expect)
            .and_then(|expect| expect.receipts)
            .unwrap();
        let read_as: Vec<Receipt> = receipts.iter().map(|entry| entry.receipt).collect();
        assert_eq!(read_as, [receipt], "{name}");
    }
    let none_of_them = |at: &str| {
        Some(one(Unfit::Malformed {
            violation: Violation {
                at: pointer(at),
                expected: "a value that exactly one schema of \"oneOf\" takes".to_owned(),
                found: Found::String,
            },
        }))
    };
    for text in ["delivered", "Sent"] {
        assert_eq!(
            refused(&expecting(text)),
            none_of_them("/expect/receipts/0/receipt"),
            "{text}"
        );
    }
    assert_eq!(
        refused(&scenario(&json!({"expect": {"status": "pending"}}))),
        none_of_them("/expect/status")
    );
}

/// A scenario whose `at` is written in an instant's form and names no instant, a day that the calendar does not have, an hour past 23, or a minute or a second past 59, passes the schema, whose pattern cannot state the calendar, and is refused at `at` (types §2.6).
///
/// The cases are the runs formats' list of those refused for the calendar: a second of 60, written with `Z` and with `+00:00`, the 30th of February, an hour of 24, and a minute of 60.
///
/// Scenario: the scenario is read with each text of that list at `at`.
///
/// Expected behavior:
/// - each is refused with `malformed` alone: at `/at`, expected "an instant that the calendar has", found a string.
#[test]
fn a_day_that_the_calendar_lacks_is_malformed_at_at() {
    for text in GIVEN_REFUSED_FOR_CALENDAR {
        assert_eq!(
            refused(&scenario(&json!({"at": text}))),
            Some(one(Unfit::Malformed {
                violation: Violation {
                    at: pointer("/at"),
                    expected: "an instant that the calendar has".to_owned(),
                    found: Found::String,
                },
            })),
            "{text:?}"
        );
    }
}

/// Returns the scenario whose `arrivals` are a request to stop and then `messages`, so that the first message is the list's second entry.
#[cfg(test)]
fn sending(messages: &[Value]) -> Value {
    let sent = messages.iter().map(|message| json!({"message": message}));
    let arrivals: Vec<Value> = [json!({"stop": {}})].into_iter().chain(sent).collect();
    scenario(&json!({"arrivals": arrivals}))
}

/// Returns a message of each of the two forms, for a receive and for a process, with `field` holding `value`.
#[cfg(test)]
fn messages(field: &str, value: &Value) -> [Value; 2] {
    [
        json!({"receive": "nudge", "payload": {}}),
        json!({"node": "pack", "name": "note", "payload": {}}),
    ]
    .map(|mut message| {
        message[field] = value.clone();
        message
    })
}

/// A scenario's message has an id of 1 to 128 characters, as the call `message` takes one, and a character is a code point, however many bytes write it (scenario §3, §6 item 1).
///
/// Scenario: the scenario is read with a message for a receive, and with one for a process, each with an id of 128 characters of three bytes each, with one of 129 such characters, and with an empty one.
///
/// Expected behavior:
/// - each message with the id of 128 characters, which is 384 bytes, is read as it is written;
/// - each with the id of 129, and each with the empty one, is refused with `malformed` alone, at the message's entry of the list, `/arrivals/1`, as a value that a schema of "anyOf" takes, found an object, since an arrival is of one of three forms, and one with such a message is of none.
#[test]
fn a_message_s_id_is_of_1_to_128_characters() {
    let longest = "\u{20ac}".repeat(128);
    assert_eq!(longest.len(), 384);
    for message in messages("id", &json!(longest)) {
        let read_back = read(&sending(std::slice::from_ref(&message)).to_string()).unwrap();
        let written = serde_json::to_value(&read_back).unwrap();
        assert_eq!(written["arrivals"][1]["message"], message);
    }
    for id in ["\u{20ac}".repeat(129), String::new()] {
        for message in messages("id", &json!(id)) {
            assert_eq!(
                refused(&sending(std::slice::from_ref(&message))),
                Some(one(Unfit::Malformed {
                    violation: Violation {
                        at: pointer("/arrivals/1"),
                        expected: "a value that a schema of \"anyOf\" takes".to_owned(),
                        found: Found::Object,
                    },
                })),
                "{message}"
            );
        }
    }
}

/// A scenario's message has a payload within a value's bound, as the call `message` takes one, and one past it is refused where the scenario is read (bounds §1, scenario §3, §6).
///
/// Scenario: the scenario is read with a message for a receive, and with one for a process, whose payload is a text of 1,048,574 letters, which is 1,048,576 bytes in its canonical form, then one of a letter more; and lists that nest 128 deep, and then 129. And it is read with the two messages that hold what is past the bound, the one for a process first.
///
/// Expected behavior:
/// - each message with the text of 1,048,576 bytes, and with the lists 128 deep, is read;
/// - each with the larger text, and with the deeper lists, is refused with `malformed` alone, at the payload, `/arrivals/1/message/payload`, in the words that `machine::past_the_bound` gives of the same value: found a string, and expecting the bound of a value's size in its canonical form; and found an array, and expecting the bound of how deep a value nests;
/// - with both messages, the first of the two alone is named.
#[test]
fn a_message_s_payload_past_a_value_s_bound_is_malformed_at_the_payload() {
    let text = |letters: usize| json!("a".repeat(letters));
    let lists = |depth: usize| (1..depth).fold(json!([]), |inner, _| json!([inner]));
    assert_eq!(text(1_048_574).to_string().len(), 1_048_576);
    for (within, past, found) in [
        (text(1_048_574), text(1_048_575), Found::String),
        (lists(128), lists(129), Found::Array),
    ] {
        for message in messages("payload", &within) {
            assert_eq!(refused(&sending(&[message])), None, "{found} at the bound");
        }
        let bound = past_the_bound(&past).unwrap().expected;
        let [to_receive, to_process] = messages("payload", &past);
        for sent in [
            vec![to_receive.clone()],
            vec![to_process.clone()],
            vec![to_process, to_receive],
        ] {
            assert_eq!(
                refused(&sending(&sent)),
                Some(one(Unfit::Malformed {
                    violation: Violation {
                        at: pointer("/arrivals/1/message/payload"),
                        expected: bound.clone(),
                        found,
                    },
                })),
                "{found} past the bound"
            );
        }
    }
}
