// SPDX-License-Identifier: Apache-2.0
//! The rows of converting §6, for a scenario beside a converted document that the check passes: its own fields, an effect's stub, a process's, a node with no stub, and what it expects. Each row of a process's and a call's stub is held beside the code, in `src/scenario/tests.rs`, over nodes named by hand, since this build's check takes no call in a document.

use std::fs;
use std::path::Path;

use cli_runtime::cut_path;
use serde_json::{Value, json};

use crate::aids::{PACK, REFUND, WAIT, beside, converted, current, hold, new_of};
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
/// Scenario: scenarios beside a document of a start and a wait that hold, one after another, a description, an instant to start at, an input, one whose `data` is `null`, one that is a number, a trigger's id, deliveries with a payload and with none and with spans in either form, each policy of the timers, a stub of the wait, stubs of nodes that the document does not have, one of them `null`, beside a `null` for the wait, the two fields that go, one that no row names, and each field stated as `null`.
///
/// Expected behavior:
/// - each stands under its name here, goes, or stands under its old name and is left, as its row says;
/// - a `data` that is `null` is left out, a `null` inside an input stays, and an input that is no object is the event as it stands;
/// - a delivery with no payload states an empty one, and a span is its count of seconds, or left as a value where it holds a month;
/// - `auto` goes without a word, `step` is said to be dropped, and another policy is left as a value;
/// - a stub of a node that takes no stand-in, or that the document does not have, is left as a field, `null` or not, and a `null` for a node that it has is no stub.
#[test]
fn each_field_of_a_scenario_becomes_what_its_row_says() {
    let at = folder("scenario");
    let document = beside(&at, WAIT);
    let cases = r#"
        description | "description":"A late refund." | {"description":"A late refund."} | |
        virtual_start_at | "virtual_start_at":"2026-01-02T03:04:05Z" | {"at":"2026-01-02T03:04:05Z"} | |
        input | "input":{"scope":{},"data":{"id":"$.input.id","none":null},"artifacts":[]} | {"event":{"scope":{},"data":{"id":"$.input.id","none":null},"artifacts":[]}} | |
        an input of no data | "input":{"data":null,"scope":{}} | {"event":{"scope":{}}} | |
        an input of another form | "input":5 | {"event":5} | |
        source | "source":"start" | {"trigger":"start"} | |
        deliveries | "deliveries":[{"after":"PT1H","receive":"note","payload":{"n":null}},{"after":90.5,"receive":"note"}] | {"arrivals":[{"after_seconds":3600,"message":{"receive":"note","payload":{"n":null}}},{"after_seconds":90.5,"message":{"receive":"note","payload":{}}}]} | |
        a span of no one count | "deliveries":[{"after":"P1M","receive":"note","payload":{}}] | {"arrivals":[{"after_seconds":"P1M","message":{"receive":"note","payload":{}}}]} | | value /deliveries/0/after
        auto | "timer_policy":"auto" | {} | |
        step | "timer_policy":"step" | {} | dropped /timer_policy |
        another policy | "timer_policy":"skip" | {"timer_policy":"skip"} | | value /timer_policy
        stubs of no node | "node_stubs":{"ghost":null,"pause":null,"other":{}} | {"stand_ins":{"ghost":null,"other":{}}} | | field /node_stubs/ghost, field /node_stubs/other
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

/// The trigger whose mapping keeps a scenario from being converted is the one that its run starts from: the one that it names, and the document's first where it names none.
///
/// Scenario: a document of two starts of which the second alone maps its event, and one of which the first alone does, each beside an old scenario that names none, one that names the first and one that names the second.
///
/// Expected behavior:
/// - a scenario whose run starts from the trigger that maps is not converted, as `input_by_mapping` of that trigger;
/// - each of the others is converted, and names the trigger that it starts from.
#[test]
fn the_mapping_that_counts_is_of_the_trigger_that_the_run_starts_from() {
    let at = folder("mapping");
    let mapped = r#""with":{"event_schema":{"type":"object"},"input_mapping":{}}"#;
    let document = |first: &str, second: &str| {
        format!(
            r#"{{"kinegraph":1,"name":"refunds","nodes":[{{"id":"start","kind":"on_start@1"{first}}},{{"id":"again","kind":"on_start@1"{second}}},{{"id":"pause","kind":"wait@1","join":"any_success","with":{{"duration_seconds":60}}}}],"edges":[{{"from":"start","to":"pause"}},{{"from":"again","to":"pause"}}]}}"#
        )
    };
    let with = format!(",{mapped}");
    let ran = |named: Option<&str>| {
        let source = named.map(|named| format!(r#","source":"{named}""#));
        let old = format!(r#"{{"name":"late"{}}}"#, source.unwrap_or_default());
        fs::write(at.join("old.json"), old).unwrap();
        let args = json!({"file": "old.json", "document": "refunds.workflow.json"});
        match converted(&args, &at) {
            Ok(_) => {
                let new = at.join("old.scenario.json");
                let text = fs::read_to_string(&new).unwrap();
                fs::remove_file(new).unwrap();
                let new: Value = serde_json::from_str(&text).unwrap();
                new["trigger"].clone()
            }
            Err(refusal) => Value::Object(refusal.details()),
        }
    };
    let refused = |trigger: &str| {
        let path = cut_path(&fs::canonicalize(at.join("old.json")).unwrap());
        json!({"path": path, "why": "input_by_mapping", "trigger": trigger})
    };

    fs::write(at.join("refunds.workflow.json"), document("", &with)).unwrap();
    assert_eq!(ran(None), json!("start"));
    assert_eq!(ran(Some("start")), json!("start"));
    assert_eq!(ran(Some("again")), refused("again"));

    fs::write(at.join("refunds.workflow.json"), document(&with, "")).unwrap();
    assert_eq!(ran(None), refused("start"));
    assert_eq!(ran(Some("start")), refused("start"));
    assert_eq!(ran(Some("again")), json!("again"));
}

/// An effect's stub becomes an answer.
///
/// Scenario: stubs of a refund, an effect, with an output; with one beside a `type` that is another word, and beside one that is a number; with an error, with one whose type is one word, and with one whose type and message are `null`; with neither; with both; with a span of no time, in either form, and with another; with where it was recorded; with a field that no row names; and one stated as `null`, which is no stub.
///
/// Expected behavior:
/// - the answer holds the output, or the error, which no further attempt follows, or an empty output where there is neither;
/// - an error's type of one word has the namespace of the refund's kind before it;
/// - a stub's `type` goes without a word, whatever it holds;
/// - a type and a message that are `null` stand so, each left as a value, since the old format required them;
/// - of both the output goes, and so does a span of some time and where it was recorded, each said to be dropped;
/// - a field that no row names is left.
#[test]
fn an_effects_stub_becomes_an_answer() {
    let at = folder("effect");
    let document = beside(&at, REFUND);
    let cases = r#"
        an output | {"type":"effect","output":{"refund_id":"r1","none":null}} | {"output":{"refund_id":"r1","none":null}} | |
        a type of another word | {"type":"foo","output":{"refund_id":"r1"}} | {"output":{"refund_id":"r1"}} | |
        a type that is a number | {"type":5,"output":{"refund_id":"r1"}} | {"output":{"refund_id":"r1"}} | |
        an error | {"error":{"type":"shop.busy","message":"Closed."}} | {"error":{"type":"shop.busy","message":"Closed.","retryable":false}} | |
        an error of one word | {"error":{"type":"sold_out","message":"Closed."}} | {"error":{"type":"shop.sold_out","message":"Closed.","retryable":false}} | |
        neither | {"type":"effect"} | {"output":{}} | |
        both | {"output":{"refund_id":"r1"},"error":{"type":"shop.busy","message":"Closed."}} | {"error":{"type":"shop.busy","message":"Closed.","retryable":false}} | dropped /node_stubs/refund/output |
        no time | {"output":{},"after":"PT0S"} | {"output":{}} | |
        no seconds | {"output":{},"after":0} | {"output":{}} | |
        some time | {"output":{},"after":"PT5S"} | {"output":{}} | dropped /node_stubs/refund/after |
        where it was recorded | {"output":{},"recorded_from":"run-1"} | {"output":{}} | dropped /node_stubs/refund/recorded_from |
        an error of nulls | {"error":{"type":null,"message":null}} | {"error":{"type":null,"message":null,"retryable":false}} | | value /node_stubs/refund/error/type, value /node_stubs/refund/error/message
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
/// Scenario: a scenario with no stub beside a document with a refund, an effect, under each `on_unstubbed`, under none, and under a word that is none of the three; and one whose `node_stubs` is a list, under `fail`, under such a word and under none.
///
/// Expected behavior:
/// - under `fail` the refund fails in one attempt, with `attempt.crashed`;
/// - under `park`, under none and under `auto_complete` it has no stand-in, and is named as answered otherwise, at `on_unstubbed` where the scenario states it;
/// - a word that is none of the three is left as a value, and nothing is written for the refund;
/// - stubs that are a list stand as `stand_ins`, left as a value, and `on_unstubbed` under its own name, left so too where it is stated.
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
        a list of stubs, fail | "node_stubs":[],"on_unstubbed":"fail" | {"stand_ins":[],"on_unstubbed":"fail"} | | value /node_stubs, value /on_unstubbed
        a list of stubs, another word | "node_stubs":[],"on_unstubbed":"skip" | {"stand_ins":[],"on_unstubbed":"skip"} | | value /node_stubs, value /on_unstubbed
        a list of stubs, none | "node_stubs":[] | {"stand_ins":[]} | | value /node_stubs
    "#;
    hold(cases, &at, &document, late, rest);
}

/// A process's stub becomes the emissions of its node, the last of them its `terminal`, and a process with no stub is given what `on_unstubbed` says of it (converting §6).
///
/// Scenario: beside a document of the packing of an order, a mounted process, scenarios give it a stub of one emission and a `terminal` that completed, one whose `terminal` failed, and one that failed with a type of one word, beside a firing that expects it; and give it no stub, under `fail`, under `park` and under `auto_complete`.
///
/// Expected behavior:
/// - each stub becomes its emissions and then one on the port of its `terminal`, with nothing said;
/// - the type of one word has the namespace of the packing's kind before it, in the stand-in and in the token;
/// - under `fail` it closes on `failed` with `closing.missing`, and under `park` it emits nothing;
/// - under `auto_complete` it has no stand-in, and is named as answered otherwise.
#[test]
fn a_process_s_stub_and_a_process_with_no_stub_become_what_their_rows_say() {
    let at = folder("process");
    let document = beside(&at, PACK);
    let cases = r#"
        completed | "node_stubs":{"pack":{"type":"process","emissions":[{"after":"PT1M","port":"boxed","payload":{"box":1}}],"terminal":{"status":"completed","payload":{"parcel":"p1"}}}} | {"stand_ins":{"pack":{"emits":[{"after_seconds":60,"port":"boxed","payload":{"box":1}},{"port":"completed","payload":{"parcel":"p1"}}]}}} | |
        failed | "node_stubs":{"pack":{"terminal":{"status":"failed","payload":{"type":"shop.lost","message":"Lost."}}}} | {"stand_ins":{"pack":{"emits":[{"port":"failed","payload":{"type":"shop.lost","message":"Lost."}}]}}} | |
        failed, of one word | "node_stubs":{"pack":{"terminal":{"status":"failed","payload":{"type":"sold_out","message":"Lost."}}}},"expectations":{"firings":[{"node":"pack","port":"failed","payload_matcher":{"/type":"sold_out"}}]} | {"stand_ins":{"pack":{"emits":[{"port":"failed","payload":{"type":"shop.sold_out","message":"Lost."}}]}},"expect":{"tokens":[{"node":"pack","port":"failed","holds":{"/type":"shop.sold_out"}}]}} | |
        no stub, fail | "on_unstubbed":"fail" | {"stand_ins":{"pack":{"emits":[{"port":"failed","payload":{"type":"closing.missing","message":"The old rehearsal failed this node with an error of its own."}}]}}} | |
        no stub, park | "on_unstubbed":"park" | {"stand_ins":{"pack":{"emits":[]}}} | |
        no stub, auto_complete | "on_unstubbed":"auto_complete" | {} | answered_otherwise /on_unstubbed@pack |
    "#;
    hold(cases, &at, &document, late, rest);
}

/// What an old scenario expects of its run becomes what the new one does.
///
/// Scenario: an old scenario expects each of the four statuses with which a rehearsal stops, in capitals; one with which none does; firings with a matcher, with a port alone and with a matcher that is a number; a send of each verdict, one delivered, alone, with a verdict stated as `null` and with one beside it, one not and one that says neither, one of a verdict that no row names, and one with a field that no row names; a hash of the whole path; and a field that no row names.
///
/// Expected behavior:
/// - each status is its word in small letters, and one with which no rehearsal stops stands as it is written, left as a value;
/// - each firing is a token, in its place, its matcher under `holds`, as it stands in whatever form;
/// - each send is its receipt, and one that names no one receipt goes, which is said, as the hash does;
/// - a verdict that no row names is left as a value, and one beside a send that was delivered, as a field that no row names, as a field;
/// - a `null` verdict goes without a word.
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
        a matcher of another form | {"firings":[{"node":"pause","payload_matcher":5}]} | {"tokens":[{"node":"pause","holds":5}]} | |
        delivered | {"sends":[{"edge":"m","delivered":true}]} | {"receipts":[{"edge":"m","receipt":"sent"}]} | |
        delivered, a null verdict | {"sends":[{"edge":"m","delivered":true,"verdict":null}]} | {"receipts":[{"edge":"m","receipt":"sent"}]} | |
        delivered, a verdict | {"sends":[{"edge":"m","delivered":true,"verdict":"guard_false"}]} | {"receipts":[{"edge":"m","receipt":"sent","verdict":"guard_false"}]} | | field /expectations/sends/0/verdict
        a send, a field that no row names | {"sends":[{"edge":"m","delivered":true,"colour":null},{"edge":"n","verdict":"guard_false","colour":"red"}]} | {"receipts":[{"edge":"m","receipt":"sent","colour":null},{"edge":"n","receipt":"guard_false","colour":"red"}]} | | field /expectations/sends/0/colour, field /expectations/sends/1/colour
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

/// A `null` in a field of a scenario that the old format required is no field left out: it stands, and is left as a value.
///
/// Scenario: scenarios beside a document of a start and a wait whose `name` is `null`, and that hold a delivery whose `receive`, a firing whose `node` and a send whose `edge` is.
///
/// Expected behavior:
/// - each stands as `null` under its name here, and is left as a value.
#[test]
fn a_null_that_an_old_scenario_required_a_value_for_is_left() {
    let at = folder("nulls-of-one");
    let document = beside(&at, WAIT);
    let cases = r#"
        a name | {"name":null} | {"name":null} | | value /name
        a delivery | {"deliveries":[{"receive":null}]} | {"arrivals":[{"message":{"receive":null,"payload":{}}}]} | | value /deliveries/0/receive
        a firing | {"expectations":{"firings":[{"node":null}]}} | {"expect":{"tokens":[{"node":null}]}} | | value /expectations/firings/0/node
        a send | {"expectations":{"sends":[{"edge":null,"delivered":true}]}} | {"expect":{"receipts":[{"edge":null,"receipt":"sent"}]}} | | value /expectations/sends/0/edge
    "#;
    hold(cases, &at, &document, str::to_owned, |new| {
        let mut top = new.as_object().cloned().unwrap();
        assert_eq!(top.remove("scenario"), Some(json!(1)));
        assert_eq!(top.remove("document"), Some(json!("refunds.workflow.json")));
        Value::Object(top)
    });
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
