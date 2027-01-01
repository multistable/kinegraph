// SPDX-License-Identifier: Apache-2.0
//! The rows of converting §6 for a process's and a call's stub, for a node of either with no stub, and for the type of an error, over nodes whose work is named by hand: this build's check takes no call in a document, so no invocation of the leaf comes to a call's, and one comes to a process's over a mounted one alone, as in `tests/convert/scenarios.rs`.

#[path = "../../tests/convert/generated.rs"]
#[expect(
    dead_code,
    reason = "the file is shared; the tests beside the code take its scenarios alone"
)]
mod generated;

use std::collections::BTreeMap;

use cli_graphs::NodeWork;
use proptest::prop_assert_eq;
use proptest::test_runner::TestRunner;
use serde_json::{Value, json};

use self::generated::scenario::{DOCUMENT, Of, scenarios};
use super::{Node, converted, nodes};
use crate::said::Said;
use crate::{document, old};

/// Returns the nodes of the document `document`, whose work is that of `checked`, each with its id.
fn nodes_of(checked: &[Of], document: &str) -> Vec<Node> {
    let document = old::read(document).unwrap();
    let checked = checked.iter().map(|(id, work)| ((*id).to_owned(), *work));
    nodes(checked.collect(), Some(&document))
}

/// Returns the scenario that the old one with `rest` beside its name becomes beside `nodes`, with what is said of it: the changes, each as its word, its pointer and the node that it names, and what is left, each as what it is and its pointer.
fn beside(nodes: &[Node], rest: &str) -> (Value, Value, Value) {
    let old = old::read(&format!(r#"{{"name":"late",{rest}}}"#)).unwrap();
    let mut said = Said::default();
    let (text, _) = converted(&old, "refunds.workflow.json", nodes, &mut said).file();
    let new: Value = serde_json::from_str(&text).unwrap();
    let (changes, left) = said.lists();
    let changes = changes
        .iter()
        .map(|change| json!([change.change, change.pointer, change.node]));
    let left = left.iter().map(|left| json!([left.what, left.pointer]));
    (new, changes.collect(), left.collect())
}

/// Returns the stand-in of the node `x`, a process or a call as `work` says, in the scenario that the old one with `rest` beside its name becomes, with what is said of it, as [`beside`] gives it.
fn stand_in(work: NodeWork, rest: &str) -> (Value, Value, Value) {
    let kind = if work == NodeWork::Call {
        "call@1"
    } else {
        "shop.pack@1"
    };
    let document = json!({"nodes": [{"id": "x", "kind": kind}]}).to_string();
    let nodes = nodes_of(&[("x", work)], &document);
    let (new, changes, left) = beside(&nodes, rest);
    (new["stand_ins"]["x"].clone(), changes, left)
}

/// Returns the lines of `table`, each as its cells, which stand between bars.
fn rows<const CELLS: usize>(table: &str) -> impl Iterator<Item = [&str; CELLS]> {
    let lines = table.lines().filter(|line| !line.trim().is_empty());
    lines.map(|line| {
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        <[&str; CELLS]>::try_from(cells).unwrap_or_else(|_| panic!("{line} is of other cells"))
    })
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
    for [stub, emits, otherwise] in rows(STUBS) {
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

/// The nodes of an old document, each by its id with its type there, and the work of the kind that it becomes.
const ORDER: [(&str, &str, NodeWork); 6] = [
    ("pack", "ctx_shop_pack", NodeWork::Process),
    ("refund", "ctx_shop_refund", NodeWork::Effect),
    ("ship", "ctx_Market_ship", NodeWork::Process),
    ("greet", "agent_task", NodeWork::Effect),
    ("write", "llm", NodeWork::Effect),
    ("pay", "workflow_call", NodeWork::Call),
];

/// The kinds that `--kind` names for two types of [`ORDER`], to which the page gives none.
const NAMED: [(&str, &str); 2] = [
    ("ctx_Market_ship", "shop.ship@1"),
    ("agent_task", "shop.greet@2"),
];

/// Returns the nodes of the document that the old one of [`ORDER`] is converted to, with the kinds of [`NAMED`].
fn order() -> Vec<Node> {
    let typed = ORDER.map(|(id, old, _)| json!({"node_id": id, "type": old}));
    let graph = json!({"nodes": typed, "edges": []});
    let old = json!({"agent_spec_version": 4, "name": "orders", "graph": graph});
    let old = old::read(&old.to_string()).unwrap();
    let named = NAMED.map(|(old, kind)| (old.to_owned(), kind.to_owned()));
    let named = BTreeMap::from(named);
    let (new, _) = document::converted(&old, &named, &mut Said::default()).file();
    nodes_of(&ORDER.map(|(id, _, work)| (id, work)), &new)
}

/// The type of an error of a node of [`ORDER`], a line of three cells between bars: the node; the type as an old scenario holds it; and as the new one does.
const TYPES: &str = r#"
    pack | "sold_out" | "shop.sold_out"
    pack | "sold_out_2" | "shop.sold_out_2"
    pack | "shop.sold_out" | "shop.sold_out"
    pack | "market.sold_out" | "market.sold_out"
    pack | "Sold_out" | "Sold_out"
    pack | "sold-out" | "sold-out"
    pack | "2_sold_out" | "2_sold_out"
    pack | "sold_out." | "sold_out."
    pack | "" | ""
    pack | 7 | 7
    pack | ["sold_out"] | ["sold_out"]
    pack | {"type":"sold_out"} | {"type":"sold_out"}
    refund | "sold_out" | "shop.sold_out"
    refund | "shop.sold_out" | "shop.sold_out"
    refund | "market.sold_out" | "market.sold_out"
    refund | "Sold_out" | "Sold_out"
    refund | "sold out" | "sold out"
    refund | 7 | 7
    ship | "sold_out" | "shop.sold_out"
    ship | "market.sold_out" | "market.sold_out"
    greet | "sold_out" | "shop.sold_out"
    greet | "Sold_out" | "Sold_out"
    write | "sold_out" | "sold_out"
    pay | "sold_out" | "sold_out"
"#;

/// An error type of one word is written with the namespace of its node's kind before it, in a stub and in what a firing expects, and any other stands as it is.
///
/// Scenario: beside the document that an old one is converted to, which holds a process and an effect of the kinds that their types give, a process and an effect of the kinds that `--kind` names, one of them for a type that holds another namespace, and an effect and a call of kinds with no namespace, a scenario gives each node a stub that fails, whose `type` names another context, and expects a firing on the port of that failure, whose matcher holds the error's type at `/type`: one word, a type that holds a dot, of the kind's namespace and of another, a text in another form, and a value that is no text.
///
/// Expected behavior:
/// - of a kind with a namespace, one word has it before it, in the stand-in and in the token alike, whether the node's type or `--kind` gave the kind;
/// - every other value stands as it is, and so does each of a node whose kind has no namespace;
/// - nothing is said of any.
#[test]
fn an_error_type_of_one_word_takes_the_namespace_of_its_node_s_kind() {
    let nodes = order();
    for [id, old, new] in rows(TYPES) {
        let node = nodes.iter().find(|node| node.id == id).unwrap();
        let [error, owned] = [old, new].map(|word| -> Value {
            serde_json::from_str(&format!(r#"{{"type":{word},"message":"None is left."}}"#))
                .unwrap()
        });
        let (port, mut stub, stand_in) = if node.work == NodeWork::Effect {
            let mut failure = owned.clone();
            failure["retryable"] = json!(false);
            ("error", json!({"error": error}), json!({"error": failure}))
        } else {
            let terminal = json!({"status": "failed", "payload": error});
            let entry = json!({"port": "failed", "payload": owned});
            (
                "failed",
                json!({"terminal": terminal}),
                json!({"emits": [entry]}),
            )
        };
        stub["type"] = json!("ctx_market_pack");
        let matcher = |error: &Value| json!({"/type": error["type"]});
        let firing = json!({"node": id, "port": port, "payload_matcher": matcher(&error)});
        let rest =
            format!(r#""node_stubs":{{"{id}":{stub}}},"expectations":{{"firings":[{firing}]}}"#);

        let (scenario, changes, left) = beside(std::slice::from_ref(node), &rest);

        assert_eq!(scenario["stand_ins"][id], stand_in, "{id} {old}");
        let token = json!({"node": id, "port": port, "holds": matcher(&owned)});
        assert_eq!(scenario["expect"]["tokens"], json!([token]), "{id} {old}");
        assert_eq!((changes, left), (json!([]), json!([])), "{id} {old}");
    }
}

/// The stubs of nodes of [`ORDER`], and of one that it does not have, that hold one word in a place that the rule does not name, each a line of three cells between bars: the node; the stub; and what it becomes.
const OTHER_STUBS: &str = r#"
    pack | {"terminal":{"status":"completed","payload":{"type":"sold_out"}}} | {"emits":[{"port":"completed","payload":{"type":"sold_out"}}]}
    pack | {"emissions":[{"port":"boxed","payload":{"type":"sold_out"}}],"terminal":{"status":"hang"}} | {"emits":[{"port":"boxed","payload":{"type":"sold_out"}}]}
    pack | {"emissions":[{"port":"failed","payload":{"type":"sold_out"}}],"terminal":{"status":"hang"}} | {"emits":[{"port":"failed","payload":{"type":"sold_out"}}]}
    pack | {"terminal":{"status":"failed","payload":{"message":"sold_out","details":{"type":"sold_out"}}}} | {"emits":[{"port":"failed","payload":{"message":"sold_out","details":{"type":"sold_out"}}}]}
    pack | {"terminal":{"status":"failed","payload":"sold_out"}} | {"emits":[{"port":"failed","payload":"sold_out"}]}
    refund | {"output":{"type":"sold_out"}} | {"output":{"type":"sold_out"}}
    refund | {"error":{"type":"shop.sold_out","message":"sold_out"}} | {"error":{"type":"shop.sold_out","message":"sold_out","retryable":false}}
    ghost | {"error":{"type":"sold_out","message":""}} | {"error":{"type":"sold_out","message":""}}
"#;

/// The firings that an old scenario expects of the nodes of [`ORDER`], and of one that it does not have, whose matcher holds one word in a place that the rule does not name.
const OTHER_FIRINGS: &str = r#"
    {"node":"pack","port":"failed","payload_matcher":{"/message":"sold_out","/details/type":"sold_out","type":"sold_out"}}
    {"node":"pack","port":"failed","payload_matcher":{"":{"type":"sold_out","message":"None is left."}}}
    {"node":"pack","port":"failed","payload_matcher":"sold_out"}
    {"node":"pack","port":"completed","payload_matcher":{"/type":"sold_out"}}
    {"node":"pack","port":"error","payload_matcher":{"/type":"sold_out"}}
    {"node":"pack","payload_matcher":{"/type":"sold_out"}}
    {"node":"refund","port":"main","payload_matcher":{"/type":"sold_out"}}
    {"node":"refund","port":"failed","payload_matcher":{"/type":"sold_out"}}
    {"node":"refund","port":"error","payload_matcher":{"/message":"sold_out"}}
    {"node":"ghost","port":"failed","payload_matcher":{"/type":"sold_out"}}
    {"node":"ghost","port":"error","payload_matcher":{"/type":"sold_out"}}
"#;

/// One word in a place that the rule does not name stands as it is, though it may be the type of an error there.
///
/// Scenario: beside the document of an order, a scenario holds one word in a payload on `completed`, in an emission on a port of the process's own and in one on `failed`, in an effect's output, beside the type of an error and inside its details, as the whole of an error, and in the error of a node that the document does not have; and it expects firings whose matcher holds one word at another pointer than `/type`, in the whole error at the pointer `""`, as the whole of the matcher, at `/type` on another port than that of the node's failure, in an entry that names no port, and at `/type` of a node that the document does not have.
///
/// Expected behavior:
/// - each stub and each firing becomes what its row says, with the word as it stands;
/// - nothing is said of any, but that the stub of the node that the document does not have is left.
#[test]
fn one_word_in_a_place_that_the_rule_does_not_name_stands_as_it_is() {
    let nodes = order();
    let of = |rest: &str| beside(&nodes, &format!(r#""on_unstubbed":"fail",{rest}"#));
    for [id, stub, new] in rows(OTHER_STUBS) {
        let (scenario, changes, left) = of(&format!(r#""node_stubs":{{"{id}":{stub}}}"#));
        let new: Value = serde_json::from_str(new).unwrap();
        assert_eq!(scenario["stand_ins"][id], new, "{id} {stub}");
        assert_eq!(changes, json!([]), "{id} {stub}");
        let ghost = json!([["field", "/node_stubs/ghost"]]);
        let expected = if id == "ghost" { ghost } else { json!([]) };
        assert_eq!(left, expected, "{id} {stub}");
    }
    for [firing] in rows(OTHER_FIRINGS) {
        let (scenario, changes, left) = of(&format!(r#""expectations":{{"firings":[{firing}]}}"#));
        let token = firing.replace("payload_matcher", "holds");
        let token: Value = serde_json::from_str(&token).unwrap();
        assert_eq!(scenario["expect"]["tokens"], json!([token]), "{firing}");
        assert_eq!((changes, left), (json!([]), json!([])), "{firing}");
    }
}

/// The nodes of a document that no check of this build takes: a trigger, a process and a call.
const NODES: [Of; 3] = [
    ("start", NodeWork::Trigger { maps: false }),
    ("talk", NodeWork::Process),
    ("pay", NodeWork::Call),
];

/// The document of [`NODES`]: the process is of a kind with the namespace that the generated scenarios are written for.
const TALK: &str = r#"{"nodes":[{"id":"start","kind":"on_start@1"},{"id":"talk","kind":"shop.talk@1"},{"id":"pay","kind":"call@1"}]}"#;

/// G1 of a scenario of a process and a call: each field of a stub of either stands in the new file as its row says, goes without a word where its row says so, or is said, and so is a process with no stub that is answered otherwise.
///
/// Scenario: 256 generated scenarios of the old format are each converted beside a trigger, a process and a call: each field that a row names, left out, stated as `null` and in each form that the row gives; a stub of each node or none, with every `terminal`; under each `on_unstubbed`; and in each object a field that no row names.
///
/// Expected behavior:
/// - the new file is what the rows make of the old one, field by field, and holds nothing more;
/// - each part that goes with a word, that may mean something else or that is left is said, at its place, and each node that is answered otherwise, and nothing else is.
#[test]
fn nothing_of_a_stub_of_a_process_or_a_call_goes_unsaid() {
    let nodes = nodes_of(&NODES, TALK);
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
