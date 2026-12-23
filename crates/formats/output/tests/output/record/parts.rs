// SPDX-License-Identifier: Apache-2.0
//! A run's record, against the schema that the crate writes for its parts. The values are the runs crate's, whose own test holds the exact JSON that they write.

use kinegraph_runs::record::{Run, Status};
use serde_json::{Value, json};

use crate::record_values as values;
use crate::schemas::{complaints_at, complaints_of_at, with};
use crate::worker_values::written;

/// Where the crate writes the schema of a record's parts.
const SCHEMA: &str = "contracts/schemas/record.v1.json";

/// Returns the run's own fields of a run whose first step is not made: `pending`, with no edition, waiting for nothing.
fn pending_run() -> Run {
    values::run(Status::Pending, Vec::new())
}

/// Returns each part that the types write, by the definition that states it.
fn every_part() -> Vec<(&'static str, Value)> {
    let mut parts = vec![
        ("Run", written(&pending_run())),
        ("Run", written(&values::running_run())),
    ];
    parts.extend(values::ended_runs().map(|run| ("Run", written(&run))));
    parts.extend(values::firings().map(|firing| ("Firing", written(&firing))));
    parts.push(("Token", written(&values::token())));
    parts
}

/// What the types write passes the definition of its own, and the schema's root.
///
/// Scenario: the run's own fields of a pending run, of a running run with a job and a timer open and a label, of a completed run, of a failed one, of a cancelled one and of one with no key and no `started_by`; a firing of each of the seven phases, the cancelled one once after it had started and once before; and a token, are written as JSON and validated against their definitions in `contracts/schemas/record.v1.json`, each read alone, and against the schema's root.
///
/// Expected behavior:
/// - each passes its definition and the root, with no complaint.
#[test]
fn every_part_that_the_types_write_passes_its_schema() {
    for (definition, value) in every_part() {
        assert_eq!(
            complaints_of_at(SCHEMA, definition, &value),
            Ok(Vec::new()),
            "{definition}: {value}"
        );
        assert_eq!(complaints_at(SCHEMA, &value), Ok(Vec::new()), "{value}");
    }
}

/// The schema of a case of a closed set refuses a member that another case states and it does not, and one that its own case requires and that is missing; a member that no case holds is read past (API §1). A firing's work is written whole or not at all.
///
/// Scenario: parts that the types write are planted with one fault at a time and validated against their definitions: a running run with an `ended_at`, and with an `output`; a completed run with an `error`, and with no `output`; a cancelled run with an `output`, with an `error`, and with no `ended_at`; a running run whose `key` is empty, one of the edition 2, one with no edition, and one with a label whose name is not a label's; a pending run with an `ended_at`, and one with an edition; a pending firing with a `started_at`; a skipped firing with an `error`; a succeeded firing with no `ports`; a cancelled firing with `ports`, with an `error`, and with no `ended_at`; a running firing with its `attempts` taken out; an attempt that names its worker with its `handed_out_at` taken out, and one with its `ready_at` taken out; a job that is open with a timer's `name`, and a timer with a job's `handed_out`. Then a running run with a member that no case holds, and a succeeded firing whose first attempt's failure holds one.
///
/// Expected behavior:
/// - each planted part has a complaint;
/// - the run and the firing with a member that no case holds have none.
#[test]
fn a_member_of_another_case_is_refused_and_one_of_no_case_is_read_past() {
    let running = written(&values::running_run());
    let pending_run = written(&pending_run());
    let [completed, _, cancelled, _] = values::ended_runs().map(|run| written(&run));
    let [
        pending,
        running_firing,
        succeeded,
        _,
        skipped,
        _,
        stopped,
        _,
    ] = values::firings().map(|firing| written(&firing));
    let at = json!("2026-12-22T09:31:00Z");
    let taken = succeeded["attempts"][0].clone();
    let open = |index: usize| running["open"][index].clone();
    let no_output = json!({"type": "run.no_output", "message": "no output"});
    let ended = json!({"type": "run.ended", "message": "the run ended"});
    let planted = [
        ("Run", with(&running, "", "ended_at", Some(at.clone()))),
        ("Run", with(&running, "", "output", Some(json!({})))),
        (
            "Run",
            with(&completed, "", "error", Some(no_output.clone())),
        ),
        ("Run", with(&completed, "", "output", None)),
        ("Run", with(&cancelled, "", "output", Some(json!({})))),
        ("Run", with(&cancelled, "", "error", Some(no_output))),
        ("Run", with(&cancelled, "", "ended_at", None)),
        ("Run", with(&running, "", "key", Some(json!("")))),
        ("Run", with(&running, "", "edition", Some(json!(2)))),
        ("Run", with(&running, "", "edition", None)),
        (
            "Run",
            with(&running, "/labels", "Team", Some(json!("billing"))),
        ),
        ("Run", with(&pending_run, "", "ended_at", Some(at.clone()))),
        ("Run", with(&pending_run, "", "edition", Some(json!(1)))),
        ("Firing", with(&pending, "", "started_at", Some(at.clone()))),
        ("Firing", with(&skipped, "", "error", Some(ended.clone()))),
        ("Firing", with(&succeeded, "", "ports", None)),
        ("Firing", with(&stopped, "", "ports", Some(json!(["main"])))),
        ("Firing", with(&stopped, "", "error", Some(ended))),
        ("Firing", with(&stopped, "", "ended_at", None)),
        ("Firing", with(&running_firing, "", "attempts", None)),
        ("Attempt", with(&taken, "", "handed_out_at", None)),
        ("Attempt", with(&taken, "", "ready_at", None)),
        ("Open", with(&open(0), "", "name", Some(json!("wait")))),
        ("Open", with(&open(1), "", "handed_out", Some(json!(false)))),
    ];
    for (definition, value) in planted {
        assert_ne!(
            complaints_of_at(SCHEMA, definition, &value),
            Ok(Vec::new()),
            "{definition}: {value}"
        );
    }
    let mut failure_past = succeeded.clone();
    failure_past["attempts"][0]["failure"]["later"] = json!(1);
    for (definition, unknown) in [
        ("Run", with(&running, "", "later", Some(json!(1)))),
        ("Firing", failure_past),
    ] {
        assert_eq!(
            complaints_of_at(SCHEMA, definition, &unknown),
            Ok(Vec::new()),
            "{definition}: {unknown}"
        );
    }
}

/// No object of the record's schema refuses a member that it does not know, whatever type stated it, since a reader of a record reads past one (API §1, §9).
///
/// Scenario: the committed `contracts/schemas/record.v1.json` is read, and each object in it is looked at.
///
/// Expected behavior:
/// - none holds `additionalProperties` or `unevaluatedProperties` as `false`.
#[test]
fn no_object_of_the_record_s_schema_refuses_a_member_that_it_does_not_know() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let text = std::fs::read_to_string(root.join(SCHEMA)).unwrap();
    let schema: Value = serde_json::from_str(&text).unwrap();
    let mut refusing = Vec::new();
    let mut values = vec![(String::new(), &schema)];
    while let Some((at, value)) = values.pop() {
        match value {
            Value::Object(object) => {
                for keyword in ["additionalProperties", "unevaluatedProperties"] {
                    if object.get(keyword) == Some(&Value::Bool(false)) {
                        refusing.push(format!("{at}/{keyword}"));
                    }
                }
                values.extend(
                    object
                        .iter()
                        .map(|(key, value)| (format!("{at}/{key}"), value)),
                );
            }
            Value::Array(items) => {
                values.extend(
                    (items.iter().enumerate()).map(|(index, item)| (format!("{at}/{index}"), item)),
                );
            }
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }
    assert_eq!(refusing, Vec::<String>::new());
}
