// SPDX-License-Identifier: Apache-2.0
//! The rows of converting §6 for a process's and a call's stub, and for a node of either with no stub, over nodes named by hand: this build's check takes no call in a document, so no invocation of the leaf comes to a call's, and one comes to a process's over a mounted one alone, as in `tests/convert/scenarios.rs`.

#[path = "../../tests/convert/generated.rs"]
#[expect(
    dead_code,
    reason = "the file is shared; the tests beside the code take its scenarios alone"
)]
mod generated;

use cli_graphs::NodeWork;
use proptest::prop_assert_eq;
use proptest::test_runner::TestRunner;
use serde_json::{Value, json};

use self::generated::scenario::{DOCUMENT, Of, scenarios};
use super::{Node, converted};
use crate::old;
use crate::said::Said;

/// Returns the stand-in of the node `x`, of `work`, in the scenario that the old one with `rest` beside its name becomes, with what is said of it: the changes, each as its word, its pointer and the node that it names, and what is left, each as what it is and its pointer.
fn stand_in(work: NodeWork, rest: &str) -> (Value, Value, Value) {
    let old = old::read(&format!(r#"{{"name":"late",{rest}}}"#)).unwrap();
    let nodes: [Node; 1] = [("x".to_owned(), work)];
    let mut said = Said::default();
    let (text, _) = converted(&old, "refunds.workflow.json", &nodes, &mut said).file();
    let new: Value = serde_json::from_str(&text).unwrap();
    let (changes, left) = said.lists();
    let changes = changes
        .iter()
        .map(|change| json!([change.change, change.pointer, change.node]));
    let left = left.iter().map(|left| json!([left.what, left.pointer]));
    (
        new["stand_ins"]["x"].clone(),
        changes.collect(),
        left.collect(),
    )
}

/// Returns the entry on `failed` that stands where the old rehearsal failed a node with an error of its own, of the type `named`.
fn failed(named: &str) -> Value {
    let message = "The old rehearsal failed this node with an error of its own.";
    json!({"port": "failed", "payload": {"type": named, "message": message}})
}

/// The stubs of a process or of a call, each a line of three cells between bars: the stub; the emissions that it becomes, where `LOST` stands for the error that the page gives for the node's work; and the place at which a process's stub is said to be answered otherwise, where it is.
const STUBS: &str = r#"
    {"type":"process","emissions":[{"after":"PT1M","port":"found","port_id":"p1","payload":{"n":null}},{"port":"found"}],"terminal":{"status":"completed","after":5,"payload":{"n":1}}} | [{"after_seconds":60,"port":"found","payload":{"n":null}},{"port":"found"},{"after_seconds":5,"port":"completed","payload":{"n":1}}] |
    {"type":"foo","emissions":[{"port":"found"}],"terminal":{"status":"hang"}} | [{"port":"found"}] |
    {"terminal":{"status":"completed"}} | [{"port":"completed"}] | /node_stubs/x/terminal
    {"emissions":[]} | [{"port":"completed"}] | /node_stubs/x
    {"terminal":{"status":"failed","payload":{"type":"shop.busy","message":"Closed."}}} | [{"port":"failed","payload":{"type":"shop.busy","message":"Closed."}}] |
    {"terminal":{"status":"failed","after":"PT1M"}} | [{"after_seconds":60,"port":"failed","payload":LOST}] |
    {"terminal":{"status":"crash","after":60}} | [{"after_seconds":60,"port":"failed","payload":LOST}] |
    {"terminal":{"status":"crash","payload":null}} | [{"port":"failed","payload":LOST}] |
    {"emissions":[{"port":"found"}],"terminal":{"status":"hang","after":60}} | [{"port":"found"}] |
    {"terminal":{"status":"hang","payload":null}} | [] |
"#;

/// A process's and a call's stub become the emissions that its row says, the last of them on the port that closes.
///
/// Scenario: a stub of either with emissions, whose ids the old format stamped; with a `type` that is another word; with each `terminal`, that states a payload, an `after`, both or neither, and with a crash and a hang whose payload is `null`; and with none.
///
/// Expected behavior:
/// - each emission is an entry, in its order, and the id that was stamped goes without a word, as the stub's `type` does, whatever it holds;
/// - `completed` and `failed` are the last entry, on the port of that name, and `hang` is none;
/// - a `completed` with no payload is an entry of none, and so is a stub with no `terminal`; of a process each is said to be answered otherwise, at the `terminal` or at the stub, and of a call nothing is said;
/// - `failed` with no payload, and `crash`, are an error on `failed`: `closing.missing` of a process and `engine.failed` of a call;
/// - a payload that is `null` states nothing, and nothing is said of it.
#[test]
fn a_stub_of_a_process_or_a_call_becomes_its_emissions() {
    for line in STUBS.lines().filter(|line| !line.trim().is_empty()) {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        let [stub, emits, otherwise] = cells[..] else {
            panic!("{line} is of {} cells", cells.len());
        };
        for (work, named) in [
            (NodeWork::Process, "closing.missing"),
            (NodeWork::Call, "engine.failed"),
        ] {
            let error = failed(named)["payload"].to_string();
            let emits: Value = serde_json::from_str(&emits.replace("LOST", &error)).unwrap();
            let changes = if work == NodeWork::Process && !otherwise.is_empty() {
                json!([["answered_otherwise", otherwise, null]])
            } else {
                json!([])
            };
            assert_eq!(
                stand_in(work, &format!(r#""node_stubs":{{"x":{stub}}}"#)),
                (json!({"emits": emits}), changes, json!([])),
                "{work:?} {stub}"
            );
        }
    }
}

/// What no row names in a process's stub is left, in its place.
///
/// Scenario: stubs of a process whose `terminal` is of a status that no row names, whose emissions are no list, which hold a field that no row names, in the stub and in a `terminal` that hangs and that states a payload, and one of whose emissions has a `null` for its port.
///
/// Expected behavior:
/// - the `terminal` of another status stands as it stood, left as a value, with no entry for it;
/// - emissions that are no list stand as `emits`, left as a value;
/// - each field that no row names stands where it stood, left as a field, and so does the payload of a stub that hangs;
/// - the port stands as `null`, left as a value, since the old format required one.
#[test]
fn what_no_row_names_in_a_process_stub_is_left() {
    let of = |stub: &str| {
        let rest = format!(r#""node_stubs":{{"x":{stub}}}"#);
        let (stand_in, _, left) = stand_in(NodeWork::Process, &rest);
        (stand_in, left)
    };
    assert_eq!(
        of(r#"{"terminal":{"status":"lost"}}"#),
        (
            json!({"emits": [], "terminal": {"status": "lost"}}),
            json!([["value", "/node_stubs/x/terminal"]])
        )
    );
    assert_eq!(
        of(r#"{"emissions":3}"#),
        (
            json!({"emits": 3}),
            json!([["value", "/node_stubs/x/emissions"]])
        )
    );
    assert_eq!(
        of(r#"{"terminal":{"status":"hang","colour":null,"payload":{"n":1}},"colour":"red"}"#),
        (
            json!({"emits": [], "terminal": {"colour": null, "payload": {"n": 1}}, "colour": "red"}),
            json!([
                ["field", "/node_stubs/x/terminal/colour"],
                ["field", "/node_stubs/x/terminal/payload"],
                ["field", "/node_stubs/x/colour"],
            ])
        )
    );
    assert_eq!(
        of(r#"{"emissions":[{"port":null}],"terminal":{"status":"hang"}}"#),
        (
            json!({"emits": [{"port": null}]}),
            json!([["value", "/node_stubs/x/emissions/0/port"]])
        )
    );
}

/// A process and a call with no stub are given what the table of the page says under each `on_unstubbed`.
///
/// Scenario: a scenario with no stub, beside a process and beside a call, under `fail`, `park`, none and `auto_complete`.
///
/// Expected behavior:
/// - under `fail`, one entry on `failed`, whose error is `closing.missing` of the process and `engine.failed` of the call;
/// - under `park`, and under none, no entry;
/// - under `auto_complete`, one entry of the call on `completed` with no payload, and nothing of the process, which is said to be answered otherwise.
#[test]
fn a_process_or_a_call_with_no_stub_is_given_what_the_table_says() {
    let given = |work, rest: &str| {
        let (stand_in, changes, left) = stand_in(work, rest);
        assert_eq!(left, json!([]));
        (stand_in, changes)
    };
    let rule = |word: &str| format!(r#""on_unstubbed":"{word}""#);
    let none = json!([]);
    for (work, named) in [
        (NodeWork::Process, "closing.missing"),
        (NodeWork::Call, "engine.failed"),
    ] {
        let failing = (json!({"emits": [failed(named)]}), none.clone());
        assert_eq!(given(work, &rule("fail")), failing);
        let open = (json!({"emits": []}), none.clone());
        assert_eq!(given(work, &rule("park")), open);
        assert_eq!(given(work, r#""description":"Late.""#), open);
    }
    assert_eq!(
        given(NodeWork::Call, &rule("auto_complete")),
        (json!({"emits": [{"port": "completed"}]}), none)
    );
    assert_eq!(
        given(NodeWork::Process, &rule("auto_complete")),
        (
            Value::Null,
            json!([["answered_otherwise", "/on_unstubbed", "x"]])
        )
    );
}

/// The nodes of a document that no check of this build takes: a trigger, a process and a call.
const NODES: [Of; 3] = [
    ("start", NodeWork::Trigger { maps: false }),
    ("talk", NodeWork::Process),
    ("pay", NodeWork::Call),
];

/// G1 of a scenario of a process and a call: each field of a stub of either stands in the new file as its row says, goes without a word where its row says so, or is said, and so is a process with no stub that is answered otherwise.
///
/// Scenario: 256 generated scenarios of the old format are each converted beside a trigger, a process and a call: each field that a row names, left out, stated as `null` and in each form that the row gives; a stub of each node or none, with every `terminal`; under each `on_unstubbed`; and in each object a field that no row names.
///
/// Expected behavior:
/// - the new file is what the rows make of the old one, field by field, and holds nothing more;
/// - each part that goes with a word, that may mean something else or that is left is said, at its place, and each node that is answered otherwise, and nothing else is.
#[test]
fn nothing_of_a_stub_of_a_process_or_a_call_goes_unsaid() {
    let nodes = NODES.map(|(id, work)| (id.to_owned(), work));
    let text = |value: Value| value.as_str().unwrap_or_default().to_owned();
    TestRunner::default()
        .run(&scenarios(&NODES), |scenario| {
            let old = old::read(&scenario.old.to_string()).unwrap();
            let mut said = Said::default();
            let (new, _) = converted(&old, DOCUMENT, &nodes, &mut said).file();
            prop_assert_eq!(serde_json::from_str::<Value>(&new).ok(), scenario.new);
            let (changes, left) = said.lists();
            let changes = changes.into_iter().map(|change| {
                let node = change.node.map(|node| format!("@{node}"));
                let place = text(json!(change.pointer)) + &node.unwrap_or_default();
                (text(json!(change.change)), place)
            });
            let left =
                (left.into_iter()).map(|left| (text(json!(left.what)), text(json!(left.pointer))));
            let mut found: Vec<(String, String)> = changes.chain(left).collect();
            let expected = scenario.said.into_iter();
            let mut expected: Vec<(String, String)> = expected
                .map(|(word, place)| (word.to_owned(), place))
                .collect();
            found.sort();
            expected.sort();
            prop_assert_eq!(found, expected);
            Ok(())
        })
        .unwrap();
}
