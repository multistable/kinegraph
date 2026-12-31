// SPDX-License-Identifier: Apache-2.0
//! The rows of converting §6, for a scenario beside a converted document that the check passes: its own fields, an effect's stub, a node with no stub, and what it expects. Those of a process's and a call's stub, whose kinds this build's check takes in no document, are held beside the code, in `src/scenario/tests.rs`.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use crate::aids::{REFUND, WAIT, beside, current, hold, new_of};
use crate::shared::folder;

/// Returns the old scenario `late`, which holds `rest` beside its name.
fn late(rest: &str) -> String {
    format!(r#"{{"name":"late",{rest}}}"#)
}

/// Returns `new`, a scenario of [`late`], without the three fields that each has.
fn rest(new: &Value) -> Value {
    let mut top = new.as_object().cloned().unwrap();
    assert_eq!(top.remove("scenario"), Some(json!(1)));
    assert_eq!(top.remove("name"), Some(json!("late")));
    assert_eq!(top.remove("document"), Some(json!("refunds.workflow.json")));
    Value::Object(top)
}

/// Each field of an old scenario becomes what its row says.
///
/// Scenario: scenarios beside a document of a start and a wait that hold, one after another, a description, an instant to start at, an input, one whose `data` is `null`, a trigger's id, deliveries with a payload and with none and with spans in either form, each policy of the timers, a stub of the wait, the two fields that go, one that no row names, and each field stated as `null`.
///
/// Expected behavior:
/// - each stands under its name here, goes, or stands under its old name and is left, as its row says;
/// - a `data` that is `null` is left out, and a `null` inside an input stays;
/// - a delivery with no payload states an empty one, and a span is its count of seconds, or left as a value where it holds a month;
/// - `auto` goes without a word, `step` is said to be dropped, and another policy is left as a value;
/// - a stub of a node that takes no stand-in is left as a field.
#[test]
fn each_field_of_a_scenario_becomes_what_its_row_says() {
    let at = folder("scenario");
    let document = beside(&at, WAIT);
    let cases = r#"
        description | "description":"A late refund." | {"description":"A late refund."} | |
        virtual_start_at | "virtual_start_at":"2026-01-02T03:04:05Z" | {"at":"2026-01-02T03:04:05Z"} | |
        input | "input":{"scope":{},"data":{"id":"$.input.id","none":null},"artifacts":[]} | {"event":{"scope":{},"data":{"id":"$.input.id","none":null},"artifacts":[]}} | |
        an input of no data | "input":{"data":null,"scope":{}} | {"event":{"scope":{}}} | |
        source | "source":"start" | {"trigger":"start"} | |
        deliveries | "deliveries":[{"after":"PT1H","receive":"note","payload":{"n":null}},{"after":90.5,"receive":"note"}] | {"arrivals":[{"after_seconds":3600,"message":{"receive":"note","payload":{"n":null}}},{"after_seconds":90.5,"message":{"receive":"note","payload":{}}}]} | |
        a span of no one count | "deliveries":[{"after":"P1M","receive":"note","payload":{}}] | {"arrivals":[{"after_seconds":"P1M","message":{"receive":"note","payload":{}}}]} | | value /deliveries/0/after
        auto | "timer_policy":"auto" | {} | |
        step | "timer_policy":"step" | {} | dropped /timer_policy |
        another policy | "timer_policy":"skip" | {"timer_policy":"skip"} | | value /timer_policy
        a stub of no stand-in | "node_stubs":{"pause":{"type":"process","emissions":[]}} | {"stand_ins":{"pause":{"type":"process","emissions":[]}}} | | field /node_stubs/pause
        what goes | "scaffold_notes":"Made by hand.","protected":true | {} | dropped /scaffold_notes, dropped /protected |
        a field that no row names | "colour":"red" | {"colour":"red"} | | field /colour
        nulls | "description":null,"virtual_start_at":null,"input":null,"source":null,"node_stubs":null,"deliveries":null,"timer_policy":null,"on_unstubbed":null,"expectations":null,"scaffold_notes":null,"protected":null | {} | |
    "#;
    hold(cases, &at, &document, late, rest);
}

/// A scenario names the trigger that its run starts from where the document has several, the first where the old one names none.
///
/// Scenario: a document of two starts, beside an old scenario that names none and one that names the second.
///
/// Expected behavior:
/// - the first names the document's first trigger;
/// - the second names the one that it named.
#[test]
fn a_scenario_names_its_trigger_where_there_are_several() {
    let at = folder("trigger");
    let [nodes, edges] = WAIT;
    let document = current(
        &format!(r#",{{"id":"again","kind":"on_start@1"}}{nodes}"#),
        &format!(r#"{edges},{{"from":"again","to":"pause"}}"#),
    )
    .replace(
        r#""kind":"wait@1""#,
        r#""kind":"wait@1","join":"any_success""#,
    );
    fs::write(at.join("refunds.workflow.json"), document).unwrap();
    let cases = r#"
        none named | "input":{} | {"event":{},"trigger":"start"} | |
        the second named | "source":"again" | {"trigger":"again"} | |
    "#;
    let document = json!({"document": "refunds.workflow.json"});
    hold(cases, &at, &document, late, rest);
}

/// An effect's stub becomes an answer.
///
/// Scenario: stubs of a refund, an effect, with an output; with an error; with neither; with both; with a span of no time, in either form, and with another; with where it was recorded; with a field that no row names; and one stated as `null`, which is no stub.
///
/// Expected behavior:
/// - the answer holds the output, or the error, which no further attempt follows, or an empty output where there is neither;
/// - of both the output goes, and so does a span of some time and where it was recorded, each said to be dropped;
/// - a field that no row names is left.
#[test]
fn an_effects_stub_becomes_an_answer() {
    let at = folder("effect");
    let document = beside(&at, REFUND);
    let cases = r#"
        an output | {"type":"effect","output":{"refund_id":"r1","none":null}} | {"output":{"refund_id":"r1","none":null}} | |
        an error | {"error":{"type":"shop.busy","message":"Closed."}} | {"error":{"type":"shop.busy","message":"Closed.","retryable":false}} | |
        neither | {"type":"effect"} | {"output":{}} | |
        both | {"output":{"refund_id":"r1"},"error":{"type":"shop.busy","message":"Closed."}} | {"error":{"type":"shop.busy","message":"Closed.","retryable":false}} | dropped /node_stubs/refund/output |
        no time | {"output":{},"after":"PT0S"} | {"output":{}} | |
        no seconds | {"output":{},"after":0} | {"output":{}} | |
        some time | {"output":{},"after":"PT5S"} | {"output":{}} | dropped /node_stubs/refund/after |
        where it was recorded | {"output":{},"recorded_from":"run-1"} | {"output":{}} | dropped /node_stubs/refund/recorded_from |
        a field that no row names | {"output":{},"colour":"red"} | {"output":{},"colour":"red"} | | field /node_stubs/refund/colour
        no stub | null | null | answered_otherwise @refund |
    "#;
    let within = |stub: &str| late(&format!(r#""node_stubs":{{"refund":{stub}}}"#));
    hold(cases, &at, &document, within, |new| {
        new["stand_ins"]["refund"].clone()
    });
}

/// A node with no stub is given what keeps the old scenario's meaning, and is said to be answered otherwise where this format has nothing that does.
///
/// Scenario: a scenario with no stub beside a document with a refund, an effect, under each `on_unstubbed`, under none, and under a word that is none of the three.
///
/// Expected behavior:
/// - under `fail` the refund fails in one attempt, with `attempt.crashed`;
/// - under `park`, under none and under `auto_complete` it has no stand-in, and is named as answered otherwise, at `on_unstubbed` where the scenario states it;
/// - a word that is none of the three is left as a value, and nothing is written for the refund.
#[test]
fn an_effect_with_no_stub_fails_or_is_said_to_be_answered_otherwise() {
    let at = folder("unstubbed");
    let document = beside(&at, REFUND);
    let cases = r#"
        fail | "on_unstubbed":"fail" | {"stand_ins":{"refund":{"error":{"type":"attempt.crashed","message":"The old rehearsal failed this node with an error of its own.","retryable":false}}}} | |
        park | "on_unstubbed":"park" | {} | answered_otherwise /on_unstubbed@refund |
        auto_complete | "on_unstubbed":"auto_complete" | {} | answered_otherwise /on_unstubbed@refund |
        none | "description":null | {} | answered_otherwise @refund |
        another word | "on_unstubbed":"skip" | {"on_unstubbed":"skip"} | | value /on_unstubbed
    "#;
    hold(cases, &at, &document, late, rest);
}

/// What an old scenario expects of its run becomes what the new one does.
///
/// Scenario: an old scenario expects each of the four statuses with which a rehearsal stops, in capitals; one with which none does; firings with a matcher and with a port alone; a send of each verdict, one delivered, one not and one that says neither, and one of a verdict that no row names; a hash of the whole path; and a field that no row names.
///
/// Expected behavior:
/// - each status is its word in small letters, and one with which no rehearsal stops stands as it is written, left as a value;
/// - each firing is a token, in its place, its matcher under `holds`;
/// - each send is its receipt, and one that names no one receipt goes, which is said, as the hash does;
/// - a verdict that no row names is left as a value, and a field that no row names as a field.
#[test]
fn what_a_scenario_expects_becomes_what_its_row_says() {
    let at = folder("expect");
    let document = beside(&at, WAIT);
    let cases = r#"
        completed | {"run_status":"COMPLETED"} | {"status":"completed"} | |
        failed | {"run_status":"FAILED"} | {"status":"failed"} | |
        cancelled | {"run_status":"CANCELLED"} | {"status":"cancelled"} | |
        running | {"run_status":"RUNNING"} | {"status":"running"} | |
        pending | {"run_status":"PENDING"} | {"status":"PENDING"} | | value /expectations/run_status
        terminated | {"run_status":"TERMINATED"} | {"status":"TERMINATED"} | | value /expectations/run_status
        timed out | {"run_status":"TIMED_OUT"} | {"status":"TIMED_OUT"} | | value /expectations/run_status
        firings | {"firings":[{"node":"pause","port":"main","payload_matcher":{"/n":null}},{"node":"start","payload_matcher":null}]} | {"tokens":[{"node":"pause","port":"main","holds":{"/n":null}},{"node":"start"}]} | |
        delivered | {"sends":[{"edge":"m","delivered":true}]} | {"receipts":[{"edge":"m","receipt":"sent"}]} | |
        guard_false | {"sends":[{"edge":"m","verdict":"guard_false"}]} | {"receipts":[{"edge":"m","receipt":"guard_false"}]} | |
        render_failed | {"sends":[{"edge":"m","delivered":false,"verdict":"render_failed"}]} | {"receipts":[{"edge":"m","receipt":"payload_failed"}]} | |
        no_live_child | {"sends":[{"edge":"m","verdict":"no_live_child"}]} | {"receipts":[{"edge":"m","receipt":"not_live"}]} | |
        signal_failed | {"sends":[{"edge":"m","verdict":"signal_failed"}]} | {"receipts":[{"edge":"m","receipt":"send_failed"}]} | |
        no one receipt | {"sends":[{"edge":"m","delivered":false},{"edge":"n"}]} | {"receipts":[]} | dropped /expectations/sends/0, dropped /expectations/sends/1 |
        another verdict | {"sends":[{"edge":"m","verdict":"lost"}]} | {"receipts":[{"edge":"m","receipt":"lost"}]} | | value /expectations/sends/0/verdict
        a hash | {"trajectory_hash":"sha256:0"} | {} | dropped /expectations/trajectory_hash |
        a field that no row names | {"colour":"red"} | {"colour":"red"} | | field /expectations/colour
        nulls | {"run_status":null,"firings":null,"sends":null,"trajectory_hash":null} | {} | |
    "#;
    let within = |expectations: &str| late(&format!(r#""expectations":{expectations}"#));
    hold(cases, &at, &document, within, |new| new["expect"].clone());
}

/// A new scenario names its document from the folder that it is written into.
///
/// Scenario: a scenario beside its document is converted into its own folder, and then into `new`, a folder beneath.
///
/// Expected behavior:
/// - the first names `refunds.workflow.json`, and the second `../refunds.workflow.json`.
#[test]
fn a_scenario_names_its_document_from_its_own_folder() {
    let at = folder("from");
    let mut document = beside(&at, WAIT);
    let named =
        |at: &Path, more: &Value| new_of(&late(r#""input":{}"#), at, more).file["document"].clone();
    assert_eq!(named(&at, &document), json!("refunds.workflow.json"));
    document["dir"] = json!("new");
    assert_eq!(named(&at, &document), json!("../refunds.workflow.json"));
}
