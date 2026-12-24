// SPDX-License-Identifier: Apache-2.0
//! Items 3 and 5 of scenario §6, and the order in which items 3 to 5 say each thing: a scenario's trigger and its expectations, held to its document's checked graph.

use graphs::Name;
use kinegraph_rehearsal::{Beside, fit, read};
use kinegraph_rehearsals::Unfit;
use serde_json::{Value, json};

use crate::{fitted, pointer, scenario, unfit};

/// Returns `scenario` with `trigger` taken out.
#[cfg(test)]
fn naming_no_trigger(more: &Value) -> Value {
    let mut scenario = scenario(more);
    scenario.as_object_mut().unwrap().remove("trigger");
    scenario
}

/// A scenario names a trigger of its document, or none where the document has one; the reason of one that does not stands where `trigger` would (scenario §1, §6 item 3).
///
/// Scenario: a scenario of `returns`, which has the triggers `start` and `again`, is fitted naming `again`, naming none, naming `pause`, a wait, and naming `nobody`; and one that names none is fitted to a document of the trigger `start` alone.
///
/// Expected behavior:
/// - naming `again`, it fits, and the run starts from `again`;
/// - naming none, it is refused with `trigger_not_named` at the scenario's root;
/// - naming `pause` or `nobody`, it is refused with `unknown_trigger` at `/trigger`;
/// - naming none, of the document of one trigger, it fits, and the run starts from it.
#[test]
fn a_scenario_names_a_trigger_of_its_document_or_none_of_one() {
    let again = fitted(&scenario(&json!({"trigger": "again"}))).unwrap();
    assert_eq!(again.trigger, Name("again".to_owned()));
    assert_eq!(
        unfit(&naming_no_trigger(&json!({}))),
        [Unfit::TriggerNotNamed { at: pointer("") }]
    );
    for named in ["pause", "nobody"] {
        assert_eq!(
            unfit(&scenario(&json!({"trigger": named}))),
            [Unfit::UnknownTrigger {
                at: pointer("/trigger")
            }],
            "{named}"
        );
    }
    let alone = json!({
        "kinegraph": 1,
        "name": "alone",
        "nodes": [{"id": "start", "kind": "on_start@1"}],
        "edges": []
    })
    .to_string();
    let scenario = read(&naming_no_trigger(&json!({})).to_string()).unwrap();
    let beside = Beside {
        document: Some(&alone),
        lock_file: None,
    };
    assert_eq!(
        fit(scenario, beside).unwrap().trigger,
        Name("start".to_owned())
    );
}

/// An expectation names a node, a port and a message edge that the document has (scenario §5, §6 item 5).
///
/// Scenario: a scenario expects the tokens of `refund` on `main`, of `ghost`, of `refund` on `nowhere`, of `refund` on `error` and of `after`, and the receipt `taken` of the edge `e1`; `returns` has no node `ghost`, no port `nowhere`, and, as no checked graph does in this build, no message edge.
///
/// Expected behavior:
/// - it is refused with `unknown_node` at `/expect/tokens/1/node`, `unknown_port` at `/expect/tokens/2/port` and `unknown_edge` at `/expect/receipts/0/edge`, in that order.
#[test]
fn an_expectation_names_a_node_a_port_and_an_edge_that_the_document_has() {
    let expect = json!({"expect": {
        "status": "completed",
        "tokens": [
            {"node": "refund", "port": "main"},
            {"node": "ghost"},
            {"node": "refund", "port": "nowhere"},
            {"node": "refund", "port": "error"},
            {"node": "after", "holds": {"/refund_id": "r1"}}
        ],
        "receipts": [{"edge": "e1", "receipt": "taken"}]
    }});
    assert_eq!(
        unfit(&scenario(&expect)),
        [
            Unfit::UnknownNode {
                at: pointer("/expect/tokens/1/node")
            },
            Unfit::UnknownPort {
                at: pointer("/expect/tokens/2/port")
            },
            Unfit::UnknownEdge {
                at: pointer("/expect/receipts/0/edge")
            },
        ]
    );
}

/// Items 3 to 5 are read together, and the refusal says each thing in the order of the scenario's fields, whatever order the file writes them in: the trigger first, where it would stand; then the stand-ins by their nodes' ids, compared byte by byte; then the expectations (scenario §6).
///
/// Scenario: a scenario that names no trigger of `returns` is written with `expect` before `stand_ins`; it expects a token of `ghost`, and has stand-ins for `refund`, which is answered well, `pick` and `Zed`, which `returns` lacks, and `after`, a transform.
///
/// Expected behavior:
/// - it is refused with `trigger_not_named` at the root; then `unknown_node` at `/stand_ins/Zed`, `stand_in_not_taken` at `/stand_ins/after` and `unknown_node` at `/stand_ins/pick`, since `Z` comes before every lower-case letter; then `unknown_node` at `/expect/tokens/0/node`.
#[test]
fn items_three_to_five_say_each_thing_in_the_order_of_the_scenario_s_fields() {
    let mut scenario = json!({"scenario": 1, "name": "a refund", "document": "returns.json"});
    let fields = scenario.as_object_mut().unwrap();
    fields.insert("expect".to_owned(), json!({"tokens": [{"node": "ghost"}]}));
    fields.insert(
        "stand_ins".to_owned(),
        json!({
            "refund": {"output": {"refund_id": "r1"}},
            "pick": {"output": {}},
            "Zed": {"output": {}},
            "after": {"output": {}}
        }),
    );
    assert_eq!(
        unfit(&scenario),
        [
            Unfit::TriggerNotNamed { at: pointer("") },
            Unfit::UnknownNode {
                at: pointer("/stand_ins/Zed")
            },
            Unfit::StandInNotTaken {
                at: pointer("/stand_ins/after")
            },
            Unfit::UnknownNode {
                at: pointer("/stand_ins/pick")
            },
            Unfit::UnknownNode {
                at: pointer("/expect/tokens/0/node")
            },
        ]
    );
}
