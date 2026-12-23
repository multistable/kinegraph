// SPDX-License-Identifier: Apache-2.0
//! A scenario read back from JSON by its types alone, against scenario §1 and types §2.6: what its readers make of the version, of a value written `null` and of one left out.

use kinegraph_rehearsals::{Emission, Scenario, StandIn};
use serde_json::{Value, json};

use crate::rehearsal_values as values;

/// Returns `value` read as a scenario, or none where it is refused.
fn read(value: Value) -> Option<Scenario> {
    serde_json::from_value(value).ok()
}

/// Returns the bare scenario written as JSON, with `more`'s members beside its own, which they replace where they share a name.
fn bare_with(more: &Value) -> Value {
    let mut scenario = serde_json::to_value(values::bare_scenario()).unwrap();
    if let (Some(fields), Some(more)) = (scenario.as_object_mut(), more.as_object()) {
        fields.extend(more.clone());
    }
    scenario
}

/// A scenario is read back as it was written.
///
/// Scenario: the bare scenario and the whole one, which holds a field of each kind, are written as JSON and read back.
///
/// Expected behavior:
/// - each is read as the scenario that was written.
#[test]
fn a_scenario_is_read_back_as_it_was_written() {
    for scenario in [values::bare_scenario(), values::whole_scenario()] {
        assert_eq!(
            read(serde_json::to_value(&scenario).unwrap()),
            Some(scenario)
        );
    }
}

/// The version is read as the number 1 however it is written, as the schema's constant takes it, and any other number is refused (scenario §1).
///
/// Scenario: the bare scenario is read with its version written `1`, `1.0` and `2.0`.
///
/// Expected behavior:
/// - `1` and `1.0` are read, each as the bare scenario;
/// - `2.0` is refused.
#[test]
fn the_version_is_read_as_one_however_it_is_written() {
    let version = |number: Value| read(bare_with(&json!({"scenario": number})));
    assert_eq!(version(json!(1)), Some(values::bare_scenario()));
    assert_eq!(version(json!(1.0)), Some(values::bare_scenario()));
    assert_eq!(version(json!(2.0)), None);
}

/// An event and an emission's payload written `null` hold the null, and only one left out is none (types §2.6).
///
/// Scenario: the bare scenario is read with `event` written `null`, and with a stand-in for `pick` that emits on `picked` with `payload` written `null` and on `expired` with none; and again with `event` left out.
///
/// Expected behavior:
/// - the event written `null` is the null, and the one left out is none;
/// - the payload written `null` is the null, and the one left out is none.
#[test]
fn a_value_written_null_is_the_null_and_one_left_out_is_none() {
    let written = read(bare_with(&json!({
        "event": null,
        "stand_ins": {"pick": {"emits": [
            {"port": "picked", "payload": null},
            {"port": "expired"}
        ]}}
    })))
    .unwrap();
    assert_eq!(written.event, Some(Value::Null));
    let payloads = match written.stand_ins.unwrap().into_values().next() {
        Some(StandIn::Emits { emits }) => emits
            .into_iter()
            .map(|emission: Emission| emission.payload)
            .collect(),
        Some(StandIn::Answer(_) | StandIn::Attempts { attempts: _ }) | None => Vec::new(),
    };
    assert_eq!(payloads, [Some(Value::Null), None]);
    assert_eq!(read(bare_with(&json!({}))).unwrap().event, None);
}
