// SPDX-License-Identifier: Apache-2.0
//! Item 1 of scenario §6: a scenario's file read as the check reads one, held to the scenario's published schema, and read by its type.

use found::Found;
use kinegraph_rehearsal::{Fault, NotRead, read};
use kinegraph_rehearsals::{ScenarioRefusal, StandIn, Unfit};
use kinegraph_runs::Violation;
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
/// Of what the schema takes, two values are known that the reader does not read: a day that the calendar lacks, which is `malformed` (`a_day_that_the_calendar_lacks_is_malformed_at_at`), and a wait that a failure names too long to hold, which is a fault of the program's own until the schema states its maximum (`a_wait_too_long_to_hold_is_a_fault_until_the_schema_states_a_maximum`).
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

/// A failure that names a wait too long for a wait to hold passes the scenario's schema and is not read by its type: the reader says so as a fault of the program's own, and tells the author nothing, until the schema states the wait's maximum and the scenario is refused as `malformed`.
///
/// Scenario: a scenario whose stand-in for `refund` fails with `shop.busy` and a `retry_after_seconds` of 1e30 is read.
///
/// Expected behavior:
/// - it is no refusal, and a fault of the program's own.
#[test]
fn a_wait_too_long_to_hold_is_a_fault_until_the_schema_states_a_maximum() {
    let long = scenario(&json!({"stand_ins": {"refund": {"error": {
        "type": "shop.busy", "message": "The desk is closed.", "retryable": true,
        "retry_after_seconds": 1e30
    }}}}));
    assert!(matches!(
        read(&long.to_string()),
        Err(NotRead::Fault(Fault::NotReadByItsType(_)))
    ));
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
                reasons: vec![Unfit::FileRefused {
                    findings: findings.into_iter().map(Into::into).collect()
                }]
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
/// - the stand-in at its place, found an object.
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
    let Some(ScenarioRefusal { reasons }) = refused(&both) else {
        panic!("a stand-in with both answers is refused");
    };
    let [Unfit::Malformed { violation }] = reasons.as_slice() else {
        panic!("{reasons:?}");
    };
    assert!(
        violation.at.as_str().starts_with("/stand_ins/refund"),
        "{violation:?}"
    );
}

/// A scenario whose `at` is written in an instant's form and names a day, or a second, that the calendar lacks passes the schema, whose pattern cannot state the calendar, and is refused at `at` (types §2.6).
///
/// Scenario: the scenario is read with each text of the runs formats' list of those refused for the calendar at `at`.
///
/// Expected behavior:
/// - each is refused with `malformed` alone: at `/at`, expected "an instant of a day that the calendar has", found a string.
#[test]
fn a_day_that_the_calendar_lacks_is_malformed_at_at() {
    for text in GIVEN_REFUSED_FOR_CALENDAR {
        assert_eq!(
            refused(&scenario(&json!({"at": text}))),
            Some(one(Unfit::Malformed {
                violation: Violation {
                    at: pointer("/at"),
                    expected: "an instant of a day that the calendar has".to_owned(),
                    found: Found::String,
                },
            })),
            "{text:?}"
        );
    }
}
