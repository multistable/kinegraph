// SPDX-License-Identifier: Apache-2.0
//! The rows of the first table of converting §3: the top of an old document, the fields that every node has, its edges and its message edges, and a guard.

use serde_json::{Value, json};

use crate::aids::{hold, of_node};
use crate::shared::folder;

/// Returns an old document of the workflow `refunds` with no node, whose top holds `more` beside its own fields.
fn of_top(more: &str) -> String {
    format!(
        r#"{{"agent_spec_version":4,"name":"refunds","graph":{{"nodes":[],"edges":[]}},{more}}}"#
    )
}

/// Returns `new` without the fields that every document of [`of_top`] has, but for those that `kept` names.
fn beside(new: &Value, kept: &[&str]) -> Value {
    let mut top = new.as_object().cloned().unwrap();
    for common in ["kinegraph", "name", "nodes", "edges", "input_schema"] {
        if !kept.contains(&common) {
            top.remove(common);
        }
    }
    Value::Object(top)
}

/// Returns an old document of the workflow `refunds` with no node, whose `graph` holds `more` beside its lists.
fn of_graph(more: &str) -> String {
    format!(
        r#"{{"agent_spec_version":4,"name":"refunds","graph":{{"nodes":[],"edges":[],{more}}}}}"#
    )
}

/// Each field of an old document, at its top and under `graph`, becomes what its row says, and a field that no row names there stands where it stood and is left.
///
/// Scenario: documents whose top holds, one after another, a description, one stated as `null`, each of the five fields that go, one of them as `null`, a field that no row names, the three fields that the old format held under `graph`, and one whose name the new document's own field has; and whose `graph` holds an output, its version, a field that no row names and one that the old format held at the top, or lists and a node of another form, or is no object.
///
/// Expected behavior:
/// - each stands under its name here, goes and is said to be dropped, or stands under its old name and is said to be left, as its row says;
/// - an `output`, `message_edges` and an `input_data_schema` at the top are left as fields, as a `description` under `graph` is, in a `graph` of such fields alone;
/// - a field whose name is taken goes, and is said to be dropped, and the new document's own stands;
/// - a field stated as `null`, and the version that `graph` states, go without a word, but for `graph` and its `nodes`, which are left as values.
#[test]
fn each_field_of_a_document_becomes_what_its_row_says() {
    let at = folder("top");
    let cases = r#"
        description | "description":"Refund an order." | {"description":"Refund an order."} |  |
        a null description | "description":null | {} |  |
        display_name | "display_name":"Refunds" | {} | dropped /display_name |
        language | "language":"en" | {} | dropped /language |
        priority | "priority":3 | {} | dropped /priority |
        terminations | "terminations":[] | {} | dropped /terminations |
        outcome_policies | "outcome_policies":{} | {} | dropped /outcome_policies |
        a null field that goes | "language":null | {} |  |
        a field that no row names | "colour":["red"] | {"colour":["red"]} |  | field /colour
        a field whose name a field here has | "kinds":1,"messages":[] | {"kinds":1,"messages":[]} |  | field /kinds, field /messages
        an output at the top | "output":{"id":{"$path":"$.input.data.id"}} | {"output":{"id":{"$path":"$.input.data.id"}}} |  | field /output
        message edges at the top | "message_edges":[{"id":"m"}] | {"message_edges":[{"id":"m"}]} |  | field /message_edges
        a schema at the top | "input_data_schema":{"type":"object"} | {"input_data_schema":{"type":"object"}} |  | field /input_data_schema
    "#;
    hold(cases, &at, &json!({}), of_top, |new| beside(new, &[]));
    let taken = r#"
        a field whose name is taken | "nodes":[7] | {"nodes":[]} | dropped /nodes |
    "#;
    hold(taken, &at, &json!({}), of_top, |new| {
        beside(new, &["nodes"])
    });

    let graphs = r#"
        output | {"nodes":[],"output":{"id":{"$path":"$.steps.refund.output.id"}}} | {"nodes":[],"output":{"id":{"$expr":"$.steps.refund.output.id"}}} |  |
        the version of the file | {"schema_version":"4.1","nodes":[],"edges":[]} | {"nodes":[],"edges":[]} |  |
        a field of the graph that no row names | {"nodes":[],"colour":"red","description":"Refund."} | {"nodes":[],"graph":{"colour":"red","description":"Refund."}} |  | field /graph/colour, field /graph/description
        nodes that are no list | {"nodes":{}} | {"nodes":{}} |  | value /graph/nodes
        null nodes | {"nodes":null,"edges":null} | {"nodes":null} |  | value /graph/nodes
        a graph that is no object | [1] | {"graph":[1]} |  | value /graph
        a null graph | null | {"graph":null} |  | value /graph
        a node that is no object | {"nodes":[7]} | {"nodes":[7]} |  | value /graph/nodes/0
    "#;
    let within =
        |graph: &str| format!(r#"{{"agent_spec_version":4,"name":"refunds","graph":{graph}}}"#);
    hold(graphs, &at, &json!({}), within, |new| {
        let mut top = beside(new, &["nodes", "edges"]);
        top.as_object_mut().unwrap().remove("input_schema");
        top
    });
}

/// The version of the old format becomes this one's, and the document's name stays, left where it names no workflow.
///
/// Scenario: a document named `refunds`; and documents named `Order refunds`, 7 and nothing.
///
/// Expected behavior:
/// - the first holds `kinegraph` as 1 and its name, with nothing said;
/// - the second and the third hold their name as it stood, which is left as a value;
/// - the last holds no name.
#[test]
fn the_version_is_this_formats_and_a_name_stays() {
    let at = folder("version");
    let cases = r#"
        a name | "name":"refunds", | {"kinegraph":1,"name":"refunds"} |  |
        a sentence | "name":"Order refunds", | {"kinegraph":1,"name":"Order refunds"} |  | value /name
        a number | "name":7, | {"kinegraph":1,"name":7} |  | value /name
        no name |  | {"kinegraph":1} |  |
    "#;
    let within = |name: &str| {
        format!(r#"{{{name}"agent_spec_version":4,"graph":{{"nodes":[],"edges":[]}}}}"#)
    };
    hold(cases, &at, &json!({}), within, |new| {
        let mut top = beside(new, &["kinegraph", "name"]);
        top.as_object_mut().unwrap().remove("nodes");
        top
    });
}

/// The schema of the input's `data` becomes that of the whole input, an object of the old format's three keys, in which it stands as it is written, and which requires `data` where it requires a key; and one that a schema's root alone may say is left.
///
/// Scenario: documents that state no `input_data_schema`; one as `null`; one that requires a key; one that requires an empty list; and four that hold `$schema`, `$id`, `$ref` and `$dynamicRef`, the first two at the root and the others inside.
///
/// Expected behavior:
/// - each of the first four has an `input_schema` of `scope`, `data` and `artifacts` and of no other key, whose `data` is the old schema, or any object where there is none;
/// - the one that requires a key requires `data`, and no other does;
/// - each of the last four has no `input_schema`, and its `input_data_schema` as it stood, left as a field.
#[test]
fn the_schema_of_the_data_becomes_that_of_the_input() {
    let at = folder("schema");
    let whole = |data: &str, required: &str| {
        format!(
            r#"{{"input_schema":{{"type":"object","properties":{{"scope":{{"type":"object"}},"data":{data},"artifacts":{{"type":"array"}}}},{required}"additionalProperties":false}}}}"#
        )
    };
    let requiring = r#"{"type":"object","properties":{"id":{"type":"string"}},"required":["id"]}"#;
    let requiring_none = r#"{"type":"object","required":[],"title":"$.input.id"}"#;
    let stated = |schema: &str| format!(r#""input_data_schema":{schema}"#);
    let written = [
        (
            r#""schema_version":"4.1""#.to_owned(),
            whole(r#"{"type":"object"}"#, ""),
        ),
        (stated("null"), whole(r#"{"type":"object"}"#, "")),
        (
            stated(requiring),
            whole(requiring, r#""required":["data"],"#),
        ),
        (stated(requiring_none), whole(requiring_none, "")),
    ];
    for (old, new) in &written {
        hold(
            &format!("{old} | {old} | {new} | |"),
            &at,
            &json!({}),
            of_graph,
            |new| beside(new, &["input_schema"]),
        );
    }
    for schema in [
        r#"{"$schema":"http://json-schema.org/draft-07/schema#","type":"object"}"#,
        r#"{"$id":"input","type":"object"}"#,
        r##"{"type":"object","properties":{"a":{"$ref":"#/$defs/a"}}}"##,
        r##"{"type":"object","allOf":[{"$dynamicRef":"#a"}]}"##,
    ] {
        let old = stated(schema);
        let case = format!("{schema} | {old} | {{{old}}} | | field /graph/input_data_schema");
        hold(&case, &at, &json!({}), of_graph, |new| {
            beside(new, &["input_schema"])
        });
    }
}

/// Each field that every node has becomes what its row says.
///
/// Scenario: nodes of a wait that state, one after another, a label, a description and a time limit; each of the six joins, one of no such word, and `null`; each word of `on_error` and another; a guard; and a `retry` of its four fields, of a most between two attempts, of `null`s, of a field that no row names, and of no object.
///
/// Expected behavior:
/// - each stands under its name here with its value, `fail_graph` as `fail_run`;
/// - a word that this format does not have, and a `retry` that is no object, stand at their place and are left as values;
/// - what a `retry` does not have here stands under its old name, and is left as a field, a `null` of a field that no row names too.
#[test]
fn each_field_that_every_node_has_becomes_what_its_row_says() {
    let at = folder("common");
    let cases = r#"
        label | "label":"Hold" | {"label":"Hold"} |  |
        description | "description":"Hold it, $.input.id." | {"description":"Hold it, $.input.id."} |  |
        timeout_seconds | "timeout_seconds":30 | {"timeout_seconds":30} |  |
        all_success | "join_rule":"all_success" | {"join":"all_success"} |  |
        none_failed_min_one_success | "join_rule":"none_failed_min_one_success" | {"join":"none_failed_min_one_success"} |  |
        all_done | "join_rule":"all_done" | {"join":"all_done"} |  |
        any_success | "join_rule":"any_success" | {"join":"any_success"} |  |
        any_failed | "join_rule":"any_failed" | {"join":"any_failed"} |  |
        all_failed | "join_rule":"all_failed" | {"join":"all_failed"} |  |
        a join of no such word | "join_rule":"one_success" | {"join":"one_success"} |  | value /graph/nodes/0/join_rule
        a null join | "join_rule":null | {} |  |
        fail_graph | "on_error":"fail_graph" | {"on_error":"fail_run"} |  |
        continue | "on_error":"continue" | {"on_error":"continue"} |  |
        an on_error of no such word | "on_error":"stop" | {"on_error":"stop"} |  | value /graph/nodes/0/on_error
        a guard | "when":{"op":"exists","subject":"$.input.data"} | {"when":{"op":"exists","subject":"$.input.data"}} |  |
        retry | "retry":{"maximum_attempts":5,"initial_interval_seconds":2,"backoff_coefficient":1.5,"non_retryable_error_types":["shop.gone"]} | {"retry":{"attempts":5,"first_seconds":2,"factor":1.5,"non_retryable_error_types":["shop.gone"]}} |  |
        a retry with a most | "retry":{"maximum_attempts":5,"maximum_interval_seconds":60,"colour":1} | {"retry":{"attempts":5,"maximum_interval_seconds":60,"colour":1}} |  | field /graph/nodes/0/retry/maximum_interval_seconds, field /graph/nodes/0/retry/colour
        a retry of nulls | "retry":{"maximum_attempts":null,"maximum_interval_seconds":null,"colour":null} | {"retry":{"colour":null}} | | field /graph/nodes/0/retry/colour
        a retry that is no object | "retry":3 | {"retry":3} |  | value /graph/nodes/0/retry
    "#;
    let within = |fields: &str| of_node(&format!(r#"{{"node_id":"hold","type":"wait",{fields}}}"#));
    hold(cases, &at, &json!({}), within, |new| {
        let mut node = new["nodes"][0].as_object().cloned().unwrap();
        assert_eq!(node.remove("id"), Some(json!("hold")));
        assert_eq!(node.remove("kind"), Some(json!("wait@1")));
        Value::Object(node)
    });
}

/// A node that more than one edge enters and that states no join gets the one that the old format took for it, but a collect and a receive, which take none here; and what those two state of a join, a guard, and a receive's `on_error`, is left.
///
/// Scenario: a wait, an unknown node, a collect and a receive, each entered by two edges and with no join, then a wait entered by one; and a collect and a receive that each state a join, a guard and an `on_error`.
///
/// Expected behavior:
/// - the wait and the unknown node of two edges have `join` as `all_success`, and the others have none;
/// - the collect's join and guard stand under their old names, left as fields, and its `on_error` is this format's;
/// - the receive's three stand so, each left as a field.
#[test]
fn a_node_that_several_edges_enter_names_its_join() {
    let at = folder("joins");
    let entered = |edges: usize| {
        move |node: &str| {
            let edge = |from: usize| format!(r#"{{"source":"a{from}","target":"x"}}"#);
            let edges: Vec<String> = (0..edges).map(edge).collect();
            format!(
                r#"{{"agent_spec_version":4,"name":"refunds","graph":{{"nodes":[{node}],"edges":[{}]}}}}"#,
                edges.join(",")
            )
        }
    };
    let node = |new: &Value| new["nodes"][0].clone();
    let several = r#"
        a wait | {"node_id":"x","type":"wait"} | {"id":"x","kind":"wait@1","join":"all_success"} |  |
        a node that is left | {"node_id":"x","type":"agent"} | {"id":"x","kind":"agent","join":"all_success"} |  | kind /graph/nodes/0/type
        a collect | {"node_id":"x","type":"collect"} | {"id":"x","kind":"collect@1"} |  |
        a receive | {"node_id":"x","type":"receive","receive":"note"} | {"id":"x","kind":"receive@1","with":{"name":"note"}} |  |
        a collect that states them | {"node_id":"x","type":"collect","join_rule":"all_done","when":"a > 1","on_error":"fail_graph"} | {"id":"x","kind":"collect@1","join_rule":"all_done","when":"a > 1","on_error":"fail_run"} |  | field /graph/nodes/0/join_rule, field /graph/nodes/0/when
        a receive that states them | {"node_id":"x","type":"receive","receive":"note","join_rule":"all_done","when":"a > 1","on_error":"continue"} | {"id":"x","kind":"receive@1","join_rule":"all_done","when":"a > 1","on_error":"continue","with":{"name":"note"}} |  | field /graph/nodes/0/join_rule, field /graph/nodes/0/when, field /graph/nodes/0/on_error
    "#;
    hold(several, &at, &json!({}), entered(2), node);
    let one = r#"
        a wait that one edge enters | {"node_id":"x","type":"wait"} | {"id":"x","kind":"wait@1"} |  |
    "#;
    hold(one, &at, &json!({}), entered(1), node);
}

/// Each field of an edge and of a message edge becomes what its row says.
///
/// Scenario: an edge of its two ends; one with an id, a port and a guard; one with a port stated as `null`; one with a field that no row names; and one that is no object; then message edges with no payload, with a payload stated as `null`, and with each field.
///
/// Expected behavior:
/// - each field stands under its name here, and an edge's id goes, which is said;
/// - a message edge with no payload states an empty one, and one with a payload states it with its reads written as expressions;
/// - what no row names is left as a field, and what is no object as a value.
#[test]
fn each_field_of_an_edge_becomes_what_its_row_says() {
    let at = folder("edges");
    let edges = r#"
        its ends | {"source":"a","target":"b"} | {"from":"a","to":"b"} |  |
        each field | {"id":"e","source":"a","target":"b","source_port":"large","condition":{"op":"is_null","subject":"$.input.data.id"}} | {"from":"a","port":"large","to":"b","when":{"op":"is_null","subject":"$.input.data.id"}} | dropped /graph/edges/0/id |
        nulls | {"id":null,"source":"a","target":"b","source_port":null,"condition":null} | {"from":"a","to":"b"} |  |
        a field that no row names | {"source":"a","target":"b","colour":"red"} | {"from":"a","to":"b","colour":"red"} |  | field /graph/edges/0/colour
        no object | "a to b" | "a to b" |  | value /graph/edges/0
    "#;
    let within = |edge: &str| {
        format!(
            r#"{{"agent_spec_version":4,"name":"refunds","graph":{{"nodes":[],"edges":[{edge}]}}}}"#
        )
    };
    hold(edges, &at, &json!({}), within, |new| {
        new["edges"][0].clone()
    });

    let messages = r#"
        no payload | {"id":"m","source":"a","target":"b","receive":"note"} | {"id":"m","from":"a","to":"b","receive":"note","payload":{}} |  |
        a null payload | {"id":"m","source":"a","target":"b","receive":"note","payload":null} | {"id":"m","from":"a","to":"b","receive":"note","payload":{}} |  |
        each field | {"id":"m","source":"a","target":"b","source_port":"main","receive":"note","payload":{"n":{"$path":"$.input.data.n"},"none":null},"condition":"n > 1"} | {"id":"m","from":"a","port":"main","to":"b","receive":"note","payload":{"n":{"$expr":"$.input.data.n"},"none":null},"when":"n > 1"} |  | guard /graph/message_edges/0/condition
    "#;
    let within = |message: &str| of_graph(&format!(r#""message_edges":[{message}]"#));
    hold(messages, &at, &json!({}), within, |new| {
        new["messages"][0].clone()
    });
}

/// A `null` in a field of a node, of an edge and of a message edge that the old format required is no field left out: it stands, and is left as a value.
///
/// Scenario: a wait whose `node_id` is `null`, an edge whose two ends are, and a message edge whose `id`, two ends and `receive` are, beside a `source_port` of each that is `null` too.
///
/// Expected behavior:
/// - each of the seven stands as `null` under its name here, and is left as a value;
/// - the ports go without a word.
#[test]
fn a_null_that_the_old_format_required_a_value_for_is_left() {
    let at = folder("nulls");
    let node = r#"
        a node | {"node_id":null,"type":"wait"} | {"id":null,"kind":"wait@1"} |  | value /graph/nodes/0/node_id
    "#;
    hold(node, &at, &json!({}), of_node, |new| {
        new["nodes"][0].clone()
    });
    let edges = r#"
        an edge | "edges":[{"source":null,"target":null,"source_port":null}] | {"edges":[{"from":null,"to":null}]} |  | value /graph/edges/0/source, value /graph/edges/0/target
        a message edge | "message_edges":[{"id":null,"source":null,"target":null,"source_port":null,"receive":null}] | {"messages":[{"id":null,"from":null,"to":null,"receive":null,"payload":{}}]} |  | value /graph/message_edges/0/id, value /graph/message_edges/0/source, value /graph/message_edges/0/target, value /graph/message_edges/0/receive
    "#;
    let within = |lists: &str| {
        format!(r#"{{"agent_spec_version":4,"name":"refunds","graph":{{"nodes":[],{lists}}}}}"#)
    };
    hold(edges, &at, &json!({}), within, |new| {
        let mut top = beside(new, &["edges"]);
        top.as_object_mut().unwrap().remove("nodes");
        top
    });
}

/// A guard written as a text is left, and a predicate tree becomes a predicate, key for key, with each of the 22 operators.
///
/// Scenario: an edge's guard is a text; each operator with the keys that stand beside it; a tree with the keys that its operator does not take stated as `null`, one that states such a key, and one with a key of no such name stated as `null`; a subject with an index between brackets, one of a source that has another name here, and one that is no path; an operator of no such name; and a guard that is an expression.
///
/// Expected behavior:
/// - the text stands, left as a guard, and so does one inside a tree;
/// - each operator stands with its keys, and its subject as a path of this format;
/// - a `null` of a key that another operator takes goes, one that an operator compares with stays, and another value is left as a field, as a key of no such name is, whatever it holds;
/// - an index between brackets is said;
/// - a subject that is no path, an operator of no such name and an expression stand, each left as a value.
#[test]
fn a_guard_becomes_a_predicate_or_is_left() {
    let at = folder("guards");
    let within = |guard: &str| {
        format!(
            r#"{{"agent_spec_version":4,"name":"refunds","graph":{{"nodes":[],"edges":[{{"source":"a","target":"b","condition":{guard}}}]}}}}"#
        )
    };
    let guard = |new: &Value| new["edges"][0]["when"].clone();
    let cases = r#"
        a text | "input.cents > 10" | "input.cents > 10" |  | guard /graph/edges/0/condition
        a text inside a tree | {"op":"not","condition":"a"} | {"op":"not","condition":"a"} |  | guard /graph/edges/0/condition/condition
        nulls beside an operator | {"op":"exists","subject":"$.input.data.id","value":null,"conditions":null,"condition":null} | {"op":"exists","subject":"$.input.data.id"} |  |
        a null to compare with | {"op":"equals","subject":"$.input.data.id","value":null} | {"op":"equals","subject":"$.input.data.id","value":null} |  |
        a key that its operator does not take | {"op":"exists","subject":"$.input.data.id","value":3} | {"op":"exists","subject":"$.input.data.id","value":3} |  | field /graph/edges/0/condition/value
        a null of a key of no such name | {"op":"exists","subject":"$.input.data.id","colour":null} | {"op":"exists","subject":"$.input.data.id","colour":null} |  | field /graph/edges/0/condition/colour
        a subject read by an index | {"op":"exists","subject":"$.input.data.rows[0]"} | {"op":"exists","subject":"$.input.data.rows[0]"} | index_reads /graph/edges/0/condition/subject |
        a subject of another name | {"op":"is_null","subject":"$.steps.fetch-order.output.rows.0"} | {"op":"is_null","subject":"$.steps.`fetch-order`.output.rows[0]"} |  |
        a subject that is no path | {"op":"exists","subject":"order"} | {"op":"exists","subject":"order"} |  | value /graph/edges/0/condition/subject
        a value that reads as a path | {"op":"equals","subject":"$.input.data.id","value":"$.input.id"} | {"op":"equals","subject":"$.input.data.id","value":"$.input.id"} |  |
        an operator of no such name | {"op":"between","subject":"$.input.data.id"} | {"op":"between","subject":"$.input.data.id"} |  | value /graph/edges/0/condition
        an expression | {"$expr":"true"} | {"$expr":"true"} |  | value /graph/edges/0/condition
        conditions that are no list | {"op":"and","conditions":3} | {"op":"and","conditions":3} |  | value /graph/edges/0/condition/conditions
    "#;
    hold(cases, &at, &json!({}), within, guard);

    let test = r#"{"op":"exists","subject":"$.input.data.id"}"#;
    let operators = [
        ("and", format!(r#""conditions":[{test},{test}]"#)),
        ("or", format!(r#""conditions":[{test},{test}]"#)),
        ("not", format!(r#""condition":{test}"#)),
        (
            "in",
            r#""subject":"$.input.data.id","value":["a","b"]"#.to_owned(),
        ),
        (
            "not_in",
            r#""subject":"$.input.data.id","value":["a","b"]"#.to_owned(),
        ),
        (
            "matches",
            r#""subject":"$.input.data.id","value":"^r-[0-9]+$""#.to_owned(),
        ),
    ];
    let compared = [
        "equals",
        "not_equals",
        "greater_than",
        "greater_than_or_equal",
        "less_than",
        "less_than_or_equal",
        "contains",
        "not_contains",
        "starts_with",
        "ends_with",
    ]
    .map(|op| (op, r#""subject":"$.input.data.id","value":"r""#.to_owned()));
    let alone = [
        "exists",
        "not_exists",
        "is_null",
        "is_not_null",
        "is_truthy",
        "is_falsy",
    ]
    .map(|op| (op, r#""subject":"$.input.data.id""#.to_owned()));
    let every: Vec<String> = (operators.into_iter().chain(compared).chain(alone))
        .map(|(op, beside)| format!(r#"{{"op":"{op}",{beside}}}"#))
        .collect();
    assert_eq!(every.len(), 22);
    for tree in &every {
        hold(
            &format!("{tree} | {tree} | {tree} | |"),
            &at,
            &json!({}),
            within,
            guard,
        );
    }
}
