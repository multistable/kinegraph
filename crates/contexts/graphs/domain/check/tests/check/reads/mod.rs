// SPDX-License-Identifier: Apache-2.0
//! The checks of what each read names (document §4, §5, §6, §7 items 11, 14 and 15; types
//! §2.2, rules 1 and 4): the sources that each reader may read, a reference to a node from which
//! a path of edges leads to its reader, a read of what a node emitted where only its `error`
//! leads, where a secret is read, and what an expression takes whole; and what they share: a
//! document of a start and the nodes given, and the sentence of each finding.

mod errors;
mod references;
mod secrets;
mod sources;
mod whole;

use serde_json::{Value, json};

/// Returns the document of a start and `nodes`, with `edges`, and `output` where it is given.
pub(crate) fn after_a_start(nodes: &[Value], edges: &[Value], output: Option<Value>) -> Value {
    let mut all = vec![json!({"id": "start", "kind": "on_start@1"})];
    all.extend_from_slice(nodes);
    let mut document = json!({"kinegraph": 1, "name": "reads", "nodes": all, "edges": edges});
    if let Some(output) = output {
        document["output"] = output;
    }
    document
}

/// Returns a transform `id` whose value is `value`.
pub(crate) fn transform(id: &str, value: &Value) -> Value {
    json!({"id": id, "kind": "transform@1", "with": {"value": value}})
}

/// Returns an expression of `text`.
pub(crate) fn expr(text: &str) -> Value {
    json!({"$expr": text})
}

/// Returns an edge from `from` to `to`, on `main`.
pub(crate) fn edge(from: &str, to: &str) -> Value {
    json!({"from": from, "to": to})
}

/// Returns the finding of a read of `id`, from which no path of edges leads to its reader.
pub(crate) fn no_path(id: &str) -> String {
    format!(
        "A read names a node from which a path of edges leads to its reader, and no path leads \
         from \"{id}\" to this one."
    )
}

/// Returns the finding of a read of `id`, which the document holds no node of.
pub(crate) fn no_node(id: &str) -> String {
    format!("The document holds no node \"{id}\".")
}

/// Returns the finding of a read that starts at `source`, which is no source.
pub(crate) fn no_source(source: &str) -> String {
    format!(
        "A read starts at a source, one of input, steps, now, run, space, secrets, event, and \
         this one starts at \"{source}\"."
    )
}

/// Returns the finding of a read of a node at `field`, which is none of its five.
pub(crate) fn no_field(field: &str) -> String {
    format!(
        "A node is read at one of output, successful, skipped, upstream_failed, error, and \
         \"{field}\" is none of them."
    )
}

/// Returns the finding of a read of the run at `key`, which is none of its four.
pub(crate) fn no_run_key(key: &str) -> String {
    format!(
        "The run is read at one of id, revision, started_at, depth, and \"{key}\" is none of \
         them."
    )
}

/// Returns the finding of a mapping's read of `source`, which is not `event`.
pub(crate) fn not_event(source: &str) -> String {
    format!(
        "A trigger's \"input_mapping\" reads \"event\" alone, and this read names \"{source}\"."
    )
}

/// Returns the finding of the output's read of `source`, which is neither `input` nor `steps`.
pub(crate) fn not_for_the_output(source: &str) -> String {
    format!("The output reads \"input\" and \"steps\" alone, and this read names \"{source}\".")
}

/// The finding of a read of `event` elsewhere than in a trigger.
pub(crate) const EVENT_ELSEWHERE: &str = "\"event\" is read only where a trigger reads its \
                                          event, in its \"input_mapping\" or its \"key\", and \
                                          this read stands elsewhere.";

/// The finding of a read of a secret elsewhere than as the whole of an expression in the
/// configuration of an effect or a mounted process.
pub(crate) const SECRET_ELSEWHERE: &str = "A secret is read only as the whole of an expression \
                                           in the configuration of an effect or a process, and \
                                           this read is not one.";

/// The finding of a value at a position that takes a secret, which is not the read of one.
pub(crate) const SECRET_POSITION: &str = "A position that takes a secret holds the read of one \
                                          alone, written {\"$expr\": \"secrets.<name>\"}, and \
                                          this value is not one.";
