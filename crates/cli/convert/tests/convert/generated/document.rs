// SPDX-License-Identifier: Apache-2.0
//! Generated documents of the old format: a trigger, up to four nodes, edges and message edges between them, and each field of a document's top, and what the rows of converting §3 that speak of several of these at once say of them.

use json_strategies::values;
use proptest::collection::vec;
use proptest::prelude::{BoxedStrategy, Just, Strategy, prop_oneof};
use proptest::sample::select;
use serde_json::{Value, json};

use super::nodes::{NULL, Node, fields, is_stated, nodes, odd, text, words};
use super::triggers::triggers;
use super::values::{Takes, guards, valued};
use super::{Field, Object, Part, left, list, must, optional, required, unnamed};

/// The ids of the nodes, the trigger's first.
const IDS: [&str; 5] = ["start", "one", "2", "three", "four-b"];

/// An edge: the nodes that it leaves and enters, its port, and its other fields.
type Edge = (&'static str, &'static str, Option<&'static str>, Vec<Field>);

/// Returns edges between the nodes of [`IDS`], from any port and with any of their other fields.
fn edges() -> impl Strategy<Value = Vec<Edge>> {
    let port = select(vec![None, Some("true"), Some("false"), Some("main")]);
    let more = fields(vec![
        optional("id", "", text().prop_map(|part| Part::dropped(part.old))),
        optional("condition", "when", guards()),
        unnamed("", ""),
    ]);
    vec((select(&IDS[..]), select(&IDS[..]), port, more), 0..6)
}

/// Returns message edges between the nodes of [`IDS`].
fn messages() -> impl Strategy<Value = Part> {
    let name = |name| (name, name);
    let ends = || words(IDS.map(name).to_vec());
    let payload = valued(Takes::Expression).prop_filter(NULL, is_stated);
    let message = fields(vec![
        must("id", "id", text()),
        must("source", "from", ends()),
        must("target", "to", ends()),
        optional("source_port", "port", words(vec![name("main")])),
        optional("condition", "when", guards()),
        must("receive", "receive", words(vec![name("note")])),
        optional("payload", "payload", payload),
        unnamed("", ""),
    ]);
    let message = message.prop_map(|fields| {
        let mut message = Object::of(fields);
        message.fill("payload", json!({}));
        message.part()
    });
    vec(message, 0..3).prop_map(list)
}

/// Returns the schema of the whole input whose `data` is of the schema `data`.
fn input_schema(data: Value) -> Value {
    let mut schema = json!({
        "type": "object",
        "properties": {"scope": {"type": "object"}, "artifacts": {"type": "array"}},
        "additionalProperties": false,
    });
    let requires = data["required"]
        .as_array()
        .is_some_and(|keys| !keys.is_empty());
    if requires {
        schema["required"] = json!(["data"]);
    }
    schema["properties"]["data"] = data;
    schema
}

/// Returns what a document states of the schema of its input's `data`: one that requires a key and one that requires none, each written into that of the input; one that a schema's root alone may be, which is left; and one that stands at the document's top, where no row names it.
fn data_schema() -> BoxedStrategy<Vec<Field>> {
    let moved = values().prop_filter(
        "a key that opens with `$` is a form of its own",
        |example| !example.to_string().contains("\"$"),
    );
    let moved = moved.prop_flat_map(|example| {
        let requiring =
            json!({"type": "object", "required": ["id"], "properties": {"id": {"const": example}}});
        let loose = json!({"type": "object", "properties": {"id": {"const": example}}});
        select(vec![requiring, loose])
    });
    let moved = moved.prop_map(|schema| Part::becomes(schema.clone(), input_schema(schema)));
    let rooted = select(vec!["$schema", "$id", "$ref", "$dynamicRef"]).prop_map(|key| {
        Part::stands(json!({"type": "object", "properties": {"id": {key: "#a"}}})).said("field", "")
    });
    prop_oneof![
        6 => optional("graph/input_data_schema", "input_schema", moved),
        2 => required("graph/input_data_schema", "input_data_schema", rooted),
        1 => required("input_data_schema", "input_data_schema", left()),
    ]
    .boxed()
}

/// Returns what a document states beside its version, its nodes and its edges: at its top, and under `graph`.
fn top() -> BoxedStrategy<Vec<Field>> {
    let name = prop_oneof![
        4 => Just(Part::stands(json!("refunds"))),
        1 => odd(json!("Order-Refunds")),
    ];
    let output = valued(Takes::Expression).prop_filter(NULL, is_stated);
    let mut top = vec![
        must("name", "name", name),
        optional("description", "description", text()),
        prop_oneof![
            4 => optional("graph/output", "output", output),
            1 => required("output", "output", left()),
        ]
        .boxed(),
        data_schema(),
        required("graph/schema_version", "", Just(Part::goes(json!("4.1")))),
        required("graph/message_edges", "messages", messages()),
        required("message_edges", "message_edges", left()),
        unnamed("", ""),
        unnamed("graph/", "graph/"),
    ];
    for dropped in [
        "display_name",
        "language",
        "priority",
        "terminations",
        "outcome_policies",
    ] {
        let value = values().prop_filter("a null is left out", |value| !value.is_null());
        top.push(optional(dropped, "", value.prop_map(Part::dropped)));
    }
    fields(top)
}

/// Returns `node` as a part, whose id is `id`, among `edges`, in a document whose name is `name`.
fn placed(node: Node, id: &str, edges: &[Edge], name: Option<&str>) -> Part {
    let of_webhook = node
        .fields
        .iter()
        .any(|field| field.part.new == Some(json!("on_webhook@1")));
    let mut object = Object::default();
    object.add(Field {
        from: "node_id".to_owned(),
        to: "id".to_owned(),
        part: Part::stands(json!(id)),
    });
    for mut field in node.fields {
        let states_one = field.from == "source/description" && object.has("description");
        if states_one && field.part.new.is_some() {
            field.part = Part::dropped(field.part.old);
        }
        object.add(field);
    }
    for (place, value) in node.written {
        object.fill(place, value);
    }
    if node.joins && edges.iter().filter(|(_, to, ..)| *to == id).count() > 1 {
        object.fill("join", json!("all_success"));
    }
    if node.said.is_some()
        && edges
            .iter()
            .any(|(from, _, port, _)| *from == id && *port == Some("false"))
    {
        object.fill("with/default_port", json!("false"));
    }
    if let (true, Some(name)) = (of_webhook, name) {
        object.fill("with/slug", json!(name.to_lowercase()));
    }
    let part = object.part();
    match node.said {
        Some(change) => part.said(change, ""),
        None => part,
    }
}

/// Returns `edge` as a part.
fn joined((from, to, port, more): Edge) -> Part {
    let field = |from: &str, to: &str, value: &str| Field {
        from: from.to_owned(),
        to: to.to_owned(),
        part: Part::stands(json!(value)),
    };
    let mut ends = vec![field("source", "from", from), field("target", "to", to)];
    ends.extend(port.map(|port| field("source_port", "port", port)));
    Object::of([ends, more].concat()).part()
}

/// Returns documents of the old format, each with what the page says of it.
pub(crate) fn documents() -> impl Strategy<Value = Part> {
    let nodes = (triggers(), vec(nodes(), 0..5));
    (nodes, edges(), top()).prop_map(|((trigger, nodes), edges, top)| {
        let rooted = (top.iter()).any(|field| {
            field.from == "graph/input_data_schema" && field.to == "input_data_schema"
        });
        let named = top.iter().find(|field| field.from == "name");
        let name = named.and_then(|field| field.part.old.as_str().map(str::to_owned));
        let nodes = [vec![trigger], nodes].concat().into_iter().zip(IDS);
        let nodes = nodes.map(|(node, id)| placed(node, id, &edges, name.as_deref()));
        let nodes = list(nodes.collect());
        let edges = list(edges.into_iter().map(joined).collect());
        let mut document = Object::of(top);
        for (from, to, part) in [
            (
                "agent_spec_version",
                "kinegraph",
                Part::becomes(json!(4), json!(1)),
            ),
            ("graph/nodes", "nodes", nodes),
            ("graph/edges", "edges", edges),
        ] {
            document.add(Field {
                from: from.to_owned(),
                to: to.to_owned(),
                part,
            });
        }
        if !rooted {
            document.fill("input_schema", input_schema(json!({"type": "object"})));
        }
        document.part()
    })
}
