// SPDX-License-Identifier: Apache-2.0
//! The rows of the table of kinds of converting §3, for each type but a `source`: the kind that a node of the type becomes, and what becomes of its own fields; and a node of a type to which no row gives a kind, left or of the kind that `--kind` names.

use serde_json::{Value, json};

use crate::aids::{hold, new_of, of_node};
use crate::shared::folder;

/// Returns the old document whose one node is `x`, of the type and the fields that `rest` states, beginning at its type's text.
fn typed(rest: &str) -> String {
    of_node(&format!(r#"{{"node_id":"x","type":{rest}}}"#))
}

/// Returns the first node of `new` without its id, which is `x`.
fn of_x(new: &Value) -> Value {
    let mut node = new["nodes"][0].as_object().cloned().unwrap();
    assert_eq!(node.remove("id"), Some(json!("x")));
    Value::Object(node)
}

/// A node of each type that the table gives a kind becomes a node of that kind, each of its own fields as its row says.
///
/// Scenario: for each row, a node with every field that the row names, one with none of them, and one with each field stated as `null`; nodes with a field of another form than its row gives, or with one that no row names; and an `llm` whose `model` is none of the old format's words for one.
///
/// Expected behavior:
/// - each field stands under `with`, under its name here and in its form here;
/// - a field left out, or stated as `null`, is left out, but for what a row writes in its place: a call's `arguments` and an `llm`'s `model`;
/// - an `llm`'s `model` stays, whatever it states;
/// - a call's `ports` go, which is said;
/// - a value of a form that no row gives stands at its place and is left as a value, and a field that no row names stands under its old name, left as a field.
#[test]
fn a_node_of_each_type_becomes_one_of_its_kind() {
    let at = folder("kinds");
    let cases = r#"
        transform | "transform","expression":"$.input.data.cents * 2" | {"kind":"transform@1","with":{"value":{"$expr":"$.input.data.cents * 2"}}} | |
        transform, a path | "transform","expression":"$.input.data.rows[0]" | {"kind":"transform@1","with":{"value":{"$expr":"$.input.data.rows[0]"}}} | |
        transform, no expression | "transform" | {"kind":"transform@1"} | |
        transform, a number | "transform","expression":7 | {"kind":"transform@1","with":{"value":7}} | | value /graph/nodes/0/expression
        switch | "switch","mode":"all_matches","default_port":"small","cases":[{"port":"large","condition":{"op":"is_truthy","subject":"$.input.data.large"}},{"port":"text","condition":"a > 1"}] | {"kind":"switch@1","with":{"mode":"all_matches","default_port":"small","cases":[{"port":"large","when":{"op":"is_truthy","subject":"$.input.data.large"}},{"port":"text","when":"a > 1"}]}} | | guard /graph/nodes/0/cases/1/condition
        switch, a field of a case | "switch","cases":[{"port":"large","colour":"red"},3] | {"kind":"switch@1","with":{"cases":[{"port":"large","colour":"red"},3]}} | | field /graph/nodes/0/cases/0/colour, value /graph/nodes/0/cases/1
        switch, nulls | "switch","mode":null,"default_port":null,"cases":[] | {"kind":"switch@1","with":{"cases":[]}} | |
        map | "map","over":{"$path":"$.input.data.lines"},"max_items":10,"max_concurrent":2 | {"kind":"map@1","with":{"over":{"$expr":"$.input.data.lines"},"max_items":10,"max_concurrent":2}} | |
        map, a text | "map","over":"$.input.data.lines","max_items":null | {"kind":"map@1","with":{"over":{"$expr":"$.input.data.lines"}}} | text_read /graph/nodes/0/over |
        collect | "collect","tolerated_failures":2,"straggler_timeout_seconds":60 | {"kind":"collect@1","with":{"tolerated_failures":{"count":2},"straggler_timeout_seconds":60}} | |
        collect, a fraction | "collect","tolerated_failures":0.5 | {"kind":"collect@1","with":{"tolerated_failures":{"fraction":0.5}}} | |
        collect, a whole fraction | "collect","tolerated_failures":1.0 | {"kind":"collect@1","with":{"tolerated_failures":{"fraction":1.0}}} | |
        collect, a text | "collect","tolerated_failures":"two" | {"kind":"collect@1","with":{"tolerated_failures":"two"}} | | value /graph/nodes/0/tolerated_failures
        collect, nothing | "collect","tolerated_failures":null | {"kind":"collect@1"} | |
        wait | "wait","duration_seconds":60 | {"kind":"wait@1","with":{"duration_seconds":60}} | |
        wait, until | "wait","until":{"$path":"$.input.data.due"},"duration_seconds":null | {"kind":"wait@1","with":{"until":{"$expr":"$.input.data.due"}}} | |
        emit | "emit","emit":"found","payload":{"id":{"$path":"$.input.data.id"}},"data_schema":{"type":"object","description":"$.input.id"},"cardinality":{"mode":"once"} | {"kind":"emit@1","with":{"name":"found","payload":{"id":{"$expr":"$.input.data.id"}},"data_schema":{"type":"object","description":"$.input.id"},"cap":1}} | |
        emit, repeatable | "emit","emit":"found","payload":{},"cardinality":{"mode":"repeatable","max_firings":7} | {"kind":"emit@1","with":{"name":"found","payload":{},"cap":7}} | |
        emit, repeatable with no most | "emit","emit":"found","payload":{},"cardinality":{"mode":"repeatable","max_firings":null} | {"kind":"emit@1","with":{"name":"found","payload":{}}} | |
        emit, no cardinality | "emit","emit":"found","payload":{} | {"kind":"emit@1","with":{"name":"found","payload":{}}} | |
        emit, a null cardinality | "emit","emit":"found","payload":{},"cardinality":null | {"kind":"emit@1","with":{"name":"found","payload":{}}} | |
        emit, no mode | "emit","emit":"found","payload":{},"cardinality":{} | {"kind":"emit@1","with":{"name":"found","payload":{},"cap":1}} | |
        emit, a null mode | "emit","emit":"found","payload":{},"cardinality":{"mode":null,"max_firings":null} | {"kind":"emit@1","with":{"name":"found","payload":{},"cap":1}} | |
        emit, a most of the node's | "emit","emit":"found","payload":{},"max_firings":2 | {"kind":"emit@1","with":{"name":"found","payload":{},"max_firings":2}} | | field /graph/nodes/0/max_firings
        receive | "receive","receive":"note","data_schema":{"type":"object"},"cardinality":{"mode":"once"} | {"kind":"receive@1","with":{"name":"note","data_schema":{"type":"object"},"cap":1}} | |
        receive, repeatable | "receive","receive":"note","cardinality":{"mode":"repeatable","max_firings":3} | {"kind":"receive@1","with":{"name":"note","cap":3}} | |
        workflow_call | "workflow_call","workflow":"payouts","arguments":{"id":{"$path":"$.input.data.id"},"none":null},"ports":["paid"] | {"kind":"call@1","with":{"workflow":"payouts","arguments":{"scope":{"$expr":"$.input.scope"},"data":{"id":{"$expr":"$.input.data.id"},"none":null}}}} | dropped /graph/nodes/0/ports |
        workflow_call, no arguments | "workflow_call","workflow":"payouts" | {"kind":"call@1","with":{"workflow":"payouts","arguments":{"scope":{"$expr":"$.input.scope"},"data":{}}}} | |
        workflow_call, nulls | "workflow_call","workflow":"payouts","arguments":null,"ports":null | {"kind":"call@1","with":{"workflow":"payouts","arguments":{"scope":{"$expr":"$.input.scope"},"data":{}}}} | |
        human_approval | "human_approval","title":"Refund {{ $.steps.fetch-order.output.id }}?","context":"By {{ $.workflow.id }}","timeout_seconds":600 | {"kind":"approval@1","with":{"title":"Refund {{ $.steps.`fetch-order`.output.id }}?","context":"By {{ $.run.id }}","window_seconds":600}} | |
        human_approval, no window | "human_approval","title":"Refund?","timeout_seconds":null | {"kind":"approval@1","with":{"title":"Refund?"}} | |
        llm | "llm","model":"small","prompt":"Read {{ $.input.data.note }}.","system_prompt":"Be brief.","max_tokens":100,"temperature":0.5,"output_schema":{"type":"object","title":"$.input.id"} | {"kind":"llm@1","with":{"model":"small","prompt":"Read {{ $.input.data.note }}.","system_prompt":"Be brief.","max_tokens":100,"temperature":0.5,"output_schema":{"type":"object","title":"$.input.id"}}} | |
        llm, another model | "llm","model":"gpt-9","prompt":"Read." | {"kind":"llm@1","with":{"model":"gpt-9","prompt":"Read."}} | |
        llm, no model | "llm","prompt":"Read." | {"kind":"llm@1","with":{"model":"claude-sonnet-4-6","prompt":"Read."}} | |
        llm, a null model | "llm","model":null,"prompt":"Read." | {"kind":"llm@1","with":{"model":"claude-sonnet-4-6","prompt":"Read."}} | |
        a field that no row names | "wait","duration_seconds":60,"colour":null | {"kind":"wait@1","with":{"duration_seconds":60,"colour":null}} | | field /graph/nodes/0/colour
        a kind of a context | "ctx_shop_refund_order","order_id":"$.input.data.id","note":"For {{ $.input.data.id }}","none":null,"deep":[{"$path":"$.input.data.id"}] | {"kind":"shop.refund_order@1","with":{"order_id":{"$expr":"$.input.data.id"},"note":"For {{ $.input.data.id }}","none":null,"deep":[{"$expr":"$.input.data.id"}]}} | text_read /graph/nodes/0/order_id, template_kept /graph/nodes/0/note |
        a kind of a context, no field | "ctx_shop_refund" | {"kind":"shop.refund@1"} | |
        agent | "agent","goal":"$.input.data.goal","none":null | {"kind":"agent","with":{"goal":"$.input.data.goal","none":null}} | | kind /graph/nodes/0/type
        agent_task | "agent_task","goal":"greet" | {"kind":"agent_task","with":{"goal":"greet"}} | | kind /graph/nodes/0/type
        http_request | "http_request","url":"$.input.data.url" | {"kind":"http_request","with":{"url":"$.input.data.url"}} | | kind /graph/nodes/0/type
        webhook | "webhook","body":{"$path":"$.input.data"} | {"kind":"webhook","with":{"body":{"$path":"$.input.data"}}} | | kind /graph/nodes/0/type
        a type of no name | 7 | {"kind":7} | | kind /graph/nodes/0/type
    "#;
    hold(cases, &at, &json!({}), typed, of_x);
}

/// A cardinality of a form that the old format did not write is left as it stood, in the place of the cap.
///
/// Scenario: an emit and a receive whose `cardinality` is, one after another, an object with a most beside `once` and beside no mode, of a mode of another word, of a mode that is no text, of a most that is no whole number of 1 or more, and with a key of another name; the word alone; and an object whose word stands as its `type`.
///
/// Expected behavior:
/// - each stands as `cap` as it stood, and is left as a value.
#[test]
fn a_cardinality_of_another_form_is_left() {
    let at = folder("cardinality");
    for (kind, name) in [("emit", "found"), ("receive", "note")] {
        for cardinality in [
            r#"{"mode":"once","max_firings":2}"#,
            r#"{"max_firings":2}"#,
            r#"{"mode":"twice"}"#,
            r#"{"mode":1}"#,
            r#"{"mode":"repeatable","max_firings":0}"#,
            r#"{"mode":"repeatable","max_firings":1.5}"#,
            r#"{"mode":"repeatable","max_firings":"7"}"#,
            r#"{"mode":"once","colour":null}"#,
            r#""once""#,
            r#""repeatable""#,
            r#"{"type":"repeatable"}"#,
            "1",
        ] {
            let case = format!(
                r#"{kind}, {cardinality} | "{kind}","{kind}":"{name}","cardinality":{cardinality} | {{"kind":"{kind}@1","with":{{"name":"{name}","cap":{cardinality}}}}} | | value /graph/nodes/0/cardinality"#
            );
            hold(&case, &at, &json!({}), typed, of_x);
        }
    }
}

/// A `null` in an own field that the old format required is no field left out: it stands, and is left as a value.
///
/// Scenario: a node of each type that has such a field, with that field stated as `null`; and a switch of one case, whose port and whose guard are `null`.
///
/// Expected behavior:
/// - each holds the `null` under the field's name here, an `if_else`'s as the guard of its one case, and each `null` is left as a value;
/// - of the `if_else` its change is said too.
#[test]
fn a_null_in_a_required_own_field_is_left() {
    let at = folder("required");
    for (kind, new, old, field) in [
        ("transform", "transform@1", "expression", "value"),
        ("switch", "switch@1", "cases", "cases"),
        ("map", "map@1", "over", "over"),
        ("emit", "emit@1", "emit", "name"),
        ("receive", "receive@1", "receive", "name"),
        ("workflow_call", "call@1", "workflow", "workflow"),
        ("human_approval", "approval@1", "title", "title"),
        ("llm", "llm@1", "prompt", "prompt"),
    ] {
        let case = format!(
            r#"{kind} | "{kind}","{old}":null | {{"kind":"{new}","{field}":null}} | | value /graph/nodes/0/{old}"#
        );
        hold(
            &case,
            &at,
            &json!({}),
            typed,
            |new| json!({"kind": new["nodes"][0]["kind"], field: new["nodes"][0]["with"][field]}),
        );
    }
    let guarded = r#"
        if_else | "if_else","condition":null | {"kind":"switch@1","with":{"cases":[{"port":"true","when":null}]}} | choice_rewritten /graph/nodes/0 | value /graph/nodes/0/condition
        a case | "switch","cases":[{"port":null,"condition":null}] | {"kind":"switch@1","with":{"cases":[{"port":null,"when":null}]}} | | value /graph/nodes/0/cases/0/port, value /graph/nodes/0/cases/0/condition
    "#;
    hold(guarded, &at, &json!({}), typed, of_x);
}

/// An `if_else` becomes a switch of one case, whose port is `true`, and which takes `false` by default where an edge leaves that port.
///
/// Scenario: an `if_else` that no edge leaves; one that an edge leaves by each port; one that an edge leaves by `true` alone; one whose guard is a text; and one that states none.
///
/// Expected behavior:
/// - each becomes a switch, which is said of the node, with its guard on the case of the port `true`;
/// - the second alone has `false` as its `default_port`;
/// - the guard that is a text is left, and the last has a case with no guard.
#[test]
fn an_if_else_becomes_a_switch_of_one_case() {
    let at = folder("ifelse");
    let within = |ports: &'static [&'static str]| {
        move |rest: &str| {
            let edges = ports.iter().map(|port| {
                format!(r#"{{"source":"x","source_port":"{port}","target":"{port}"}}"#)
            });
            let edges: Vec<String> = edges.collect();
            format!(
                r#"{{"agent_spec_version":4,"name":"refunds","graph":{{"nodes":[{{"node_id":"x","type":"if_else"{rest}}}],"edges":[{}]}}}}"#,
                edges.join(",")
            )
        }
    };
    let alone = r#"
        a predicate | ,"condition":{"op":"is_truthy","subject":"$.input.data.large"} | {"kind":"switch@1","with":{"cases":[{"port":"true","when":{"op":"is_truthy","subject":"$.input.data.large"}}]}} | choice_rewritten /graph/nodes/0 |
        a text | ,"condition":"a > 1" | {"kind":"switch@1","with":{"cases":[{"port":"true","when":"a > 1"}]}} | choice_rewritten /graph/nodes/0 | guard /graph/nodes/0/condition
    "#;
    hold(alone, &at, &json!({}), within(&[]), of_x);
    hold(alone, &at, &json!({}), within(&["true"]), of_x);
    let both = r#"
        a predicate | ,"condition":{"op":"is_truthy","subject":"$.input.data.large"} | {"kind":"switch@1","with":{"cases":[{"port":"true","when":{"op":"is_truthy","subject":"$.input.data.large"}}],"default_port":"false"}} | choice_rewritten /graph/nodes/0 |
        no guard |  | {"kind":"switch@1","with":{"cases":[{"port":"true"}],"default_port":"false"}} | choice_rewritten /graph/nodes/0 |
    "#;
    hold(both, &at, &json!({}), within(&["true", "false"]), of_x);
}

/// `--kind` names the kind of each node of a type to which no row gives one, and the node's own fields are then written as those of a kind that the page does not give its fields.
///
/// Scenario: a document with two nodes of `agent_task` and one of `agent`, a trigger of the type `agent_task`, and `--kind` naming `shop.greet@2` for `agent_task` and `shop.other@1` for a type that no node has.
///
/// Expected behavior:
/// - both nodes are of the kind `shop.greet@2`, with a path read as an expression, a template kept, a `null` kept and both said;
/// - the `agent` is left, and so is the trigger, a `source` as it stood;
/// - nothing is said of the type that no node has.
#[test]
fn a_kind_that_the_caller_names_is_taken_by_the_nodes_of_its_type() {
    let at = folder("named");
    let old = r#"{"agent_spec_version":4,"name":"refunds","graph":{"nodes":[
        {"node_id":"start","type":"source","source":{"type":"agent_task"}},
        {"node_id":"one","type":"agent_task","goal":"$.input.data.goal","text":"Hello {{ $.input.data.name }}","none":null},
        {"node_id":"two","type":"agent_task"},
        {"node_id":"three","type":"agent"}
    ],"edges":[]}}"#;
    let new = new_of(
        old,
        &at,
        &json!({"kind": ["agent_task=shop.greet@2", "unknown=shop.other@1"]}),
    );
    assert_eq!(
        new.file["nodes"],
        json!([
            {"id": "start", "kind": "source", "with": {"source": {"type": "agent_task"}}},
            {"id": "one", "kind": "shop.greet@2", "with": {"goal": {"$expr": "$.input.data.goal"}, "text": "Hello {{ $.input.data.name }}", "none": null}},
            {"id": "two", "kind": "shop.greet@2"},
            {"id": "three", "kind": "agent"},
        ])
    );
    let said = |items: &[(&str, &str)]| -> Vec<(String, String)> {
        let items = items.iter();
        items
            .map(|(word, at)| ((*word).to_owned(), (*at).to_owned()))
            .collect()
    };
    assert_eq!(
        new.changes(),
        said(&[
            ("text_read", "/graph/nodes/1/goal"),
            ("template_kept", "/graph/nodes/1/text"),
        ])
    );
    assert_eq!(
        new.left(),
        said(&[
            ("kind", "/graph/nodes/0/source/type"),
            ("kind", "/graph/nodes/3/type"),
        ])
    );
}
