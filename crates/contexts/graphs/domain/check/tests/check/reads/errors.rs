// SPDX-License-Identifier: Apache-2.0
//! A read of what a node emitted, where only its port `error` leads to the reader (types §2.2,
//! rule 4): nothing is emitted on `error`, so the reader reads the node's error.

use graphs::Rule;
use serde_json::{Value, json};

use super::{after_a_start, edge, expr, transform};
use crate::document::{checked, found};

/// Returns the finding of a read of what `id` emitted, where only its port `error` leads to the
/// reader, whose error is read at `error`.
fn error_alone(id: &str, error: &str) -> String {
    format!(
        "Only the port \"error\" of \"{id}\" leads to this reader, and nothing is emitted on \
         \"error\": read the node's error, at {error}."
    )
}

/// Returns the document of a start, a transform `t` after it that says `on_error: continue`, a
/// transform `r` that reads `text` after `t` on each of `ports`, and a transform `s` after `r`
/// that reads `later`; the edges on `error` carry `when` where it is given.
fn after_t(ports: &[&str], text: &str, later: &str, when: Option<&str>) -> Value {
    after(T, ports, text, later, when)
}

/// The id of the node whose error is read.
const T: &str = "t";

/// Returns the document of [`after_t`], with the node `id` in `t`'s place.
fn after(id: &str, ports: &[&str], text: &str, later: &str, when: Option<&str>) -> Value {
    let mut t = transform(id, &json!(1));
    t["on_error"] = json!("continue");
    let mut r = transform("r", &expr(text));
    if ports.len() > 1 {
        r["join"] = json!("all_done");
    }
    let mut edges = vec![edge("start", id)];
    for port in ports {
        let mut leaving = json!({"from": id, "port": port, "to": "r"});
        if let Some(when) = when.filter(|_| *port == "error") {
            leaving["when"] = expr(when);
        }
        edges.push(leaving);
    }
    edges.push(edge("r", "s"));
    after_a_start(&[t, r, transform("s", &expr(later))], &edges, None)
}

/// A read of what a node emitted is a mistake where only the node's port `error` leads to the
/// reader, as it does to the guard of an edge that leaves it; such a reader reads the node's
/// error. Where another port leads too, the read is no mistake.
///
/// Scenario: a transform `t` that says `on_error: continue`, a transform `r` after it, and a
/// transform `s` after `r`:
/// - `r` is entered by `t`'s `error` alone and reads `steps.t.output`;
/// - the same, reading `steps.t.error.type`, `steps.t.successful`, `steps.t.skipped` and
///   `steps.t.upstream_failed`;
/// - the same, and the edge on `error` has a guard that reads `steps.t.output`;
/// - `r` is entered by `t`'s `main` and `error` and reads `steps.t.output`;
/// - `r` is entered by `t`'s `error` alone and `s`, after it, reads `steps.t.output`;
/// - the first again, of a node named `t-1`, of one named `true` and of one named
///   `undefined`, each of which a read writes between backticks.
///
/// Expected behavior:
/// - the first is refused at `r`'s value, the third at the edge's guard, the fifth at `s`'s
///   value, and the last three at `r`'s, each saying that only `error` leads and where the
///   node's error is read, the last three at ``steps.`t-1`.error``, ``steps.`true`.error`` and
///   ``steps.`undefined`.error``;
/// - the second, each of its reads, and the fourth are taken.
#[test]
fn a_read_of_what_a_node_emitted_is_a_mistake_where_only_its_error_reaches_the_reader() {
    let at_r = "/nodes/2/with/value";
    let error = ["error"];
    assert_eq!(
        checked(&after_t(&error, "steps.t.output", "1", None)).unwrap_err(),
        [found(
            at_r,
            Rule::ReadNotAllowed,
            &error_alone(T, "steps.t.error")
        )]
    );
    for field in ["error.type", "successful", "skipped", "upstream_failed"] {
        let read = format!("steps.t.{field}");
        assert!(
            checked(&after_t(&error, &read, "1", None)).is_ok(),
            "{read}"
        );
    }
    let guarded = after_t(&error, "1", "1", Some("steps.t.output.value = 1"));
    assert_eq!(
        checked(&guarded).unwrap_err(),
        [found(
            "/edges/1/when",
            Rule::ReadNotAllowed,
            &error_alone(T, "steps.t.error")
        )]
    );
    assert!(checked(&after_t(&["main", "error"], "steps.t.output", "1", None)).is_ok());
    assert_eq!(
        checked(&after_t(&error, "1", "steps.t.output", None)).unwrap_err(),
        [found(
            "/nodes/3/with/value",
            Rule::ReadNotAllowed,
            &error_alone(T, "steps.t.error")
        )]
    );
    for id in ["t-1", "true", "undefined"] {
        let named = after(id, &error, &format!("steps.`{id}`.output"), "1", None);
        let error = format!("steps.`{id}`.error");
        assert_eq!(
            checked(&named).unwrap_err(),
            [found(at_r, Rule::ReadNotAllowed, &error_alone(id, &error))],
            "{id}"
        );
    }
}

/// A port of a node leads to a reader only where one of its edges enters the reader, or a node
/// from which a path leads to it: a port whose edges go elsewhere does not lead, so where only
/// `error` is left, a read of what the node emitted is a mistake.
///
/// Scenario: a transform `t` that says `on_error: continue`, whose `main` enters a transform `x`
/// that leads nowhere further and whose `error` enters a transform `r`; `r` reads
/// `steps.t.output`.
///
/// Expected behavior:
/// - the read is refused at `r`'s value, saying that only `error` leads and that the node's
///   error is read at `steps.t.error`: `main` does not lead to `r`.
#[test]
fn a_port_whose_edges_enter_neither_the_reader_nor_a_node_before_it_does_not_lead() {
    let mut t = transform(T, &json!(1));
    t["on_error"] = json!("continue");
    let nodes = [
        t,
        transform("x", &json!(1)),
        transform("r", &expr("steps.t.output")),
    ];
    let edges = [
        edge("start", T),
        edge(T, "x"),
        json!({"from": T, "port": "error", "to": "r"}),
    ];
    assert_eq!(
        checked(&after_a_start(&nodes, &edges, None)).unwrap_err(),
        [found(
            "/nodes/3/with/value",
            Rule::ReadNotAllowed,
            &error_alone(T, "steps.t.error")
        )]
    );
}
