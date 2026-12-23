// SPDX-License-Identifier: Apache-2.0
//! A read of a node, by the rule of what it names: a node that the document does not hold, as an edge's end that names one, or a node that it holds and from which no path leads to the reader.

use graphs::Rule;
use kinegraph_check::{LockFile, check, parse};
use serde_json::{Value, json};

/// Returns each finding that the check makes of a document whose start leads to `a` and `a` to `b`, beside a transform `c` that no edge reaches, with `b`'s value an expression of `read`: each as its place and its rule.
fn read(read: &str) -> Vec<(String, Rule)> {
    let transform =
        |id: &str, value: Value| json!({"id": id, "kind": "transform@1", "with": {"value": value}});
    let document = json!({
        "kinegraph": 1,
        "name": "example",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            transform("a", json!(1)),
            transform("b", json!({"$expr": read})),
            transform("c", json!(1)),
        ],
        "edges": [{"from": "start", "to": "a"}, {"from": "a", "to": "b"}, {"from": "start", "to": "c"}],
    });
    let parsed = parse(&document.to_string(), None).unwrap();
    let found = check(&parsed, &LockFile::empty()).unwrap_err();
    (found.into_iter())
        .map(|finding| (finding.at.as_str().to_owned(), finding.rule))
        .collect()
}

/// A read of a node that the document does not hold is `unknown_reference`, as an edge's end that names one is; a read of a node that it holds and from which no path leads to the reader is `not_an_ancestor`.
///
/// Scenario: `b`, after `a`, reads `steps.ghost.output`, which no node of the document is; then `steps.c.output`, of a node that the start leads to and from which no path leads to `b`.
///
/// Expected behavior:
/// - the first has one finding, at `b`'s value, `unknown_reference`;
/// - the second has one finding, at `b`'s value, `not_an_ancestor`.
#[test]
fn a_read_of_a_node_that_is_not_there_is_an_unknown_reference_and_of_one_that_is_no_ancestor_not() {
    let at = "/nodes/2/with/value".to_owned();

    assert_eq!(
        read("steps.ghost.output"),
        [(at.clone(), Rule::UnknownReference)]
    );
    assert_eq!(read("steps.c.output"), [(at, Rule::NotAnAncestor)]);
}
