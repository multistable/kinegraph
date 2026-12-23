// SPDX-License-Identifier: Apache-2.0
//! The sources that each reader may read (document §4, §5, §6, §7 items 11 and 14; types §2.2):
//! a node's, the output's and a trigger's mapping's.

use graphs::Rule;
use serde_json::{Value, json};

use super::{
    EVENT_ELSEWHERE, SECRET_ELSEWHERE, after_a_start, edge, expr, no_field, no_node, no_path,
    no_run_key, no_source, not_event, not_for_the_output, transform,
};
use crate::document::{checked, found};

/// A node's expression reads `input`, the nodes before it, `now`, `run` and `space`; each other
/// read is refused at its own position, by what it names. An index between the keys of a source
/// other than `steps` is passed over.
///
/// Scenario: a start, a literal transform `a` after it, a transform `b` after `a` and a
/// transform `later` after `b`. `b`'s value is a list of expressions that read `secrets`,
/// `event`, a key that names no source, `later`, which is after it, `b` itself, a field that a
/// node is not read at, a key that the run does not have and a node that the graph does not
/// hold; of seven that read what `b` may read: `input`, `a`'s value, `now`, the run's id, the
/// space, the whole of the run, and an index into `a`'s value; and of two that write an index
/// between the keys of a source: `run[0].deep` and `input[0].cents`.
///
/// Expected behavior:
/// - the document is refused with one finding at each of the eight reads and at `run[0].deep`,
///   at `/nodes/2/with/value/<index>`, naming what it reads that `b` may not;
/// - nothing of the seven, nor of `input[0].cents`.
#[test]
fn a_node_s_expression_reads_only_what_its_node_may_read() {
    let reads = [
        "secrets.key",
        "event",
        "nothing.here",
        "steps.later.output",
        "steps.b.output",
        "steps.a.outputs",
        "run.deep",
        "steps.ghost.output",
        "input.cents",
        "steps.a.output.value",
        "now",
        "run.id",
        "space",
        "run",
        "steps.a.output[0].value",
        "run[0].deep",
        "input[0].cents",
    ];
    let value: Value = reads.iter().map(|text| expr(text)).collect();
    let nodes = [
        transform("a", &json!(1)),
        transform("b", &value),
        transform("later", &json!(1)),
    ];
    let edges = [edge("start", "a"), edge("a", "b"), edge("b", "later")];
    let at = |index: usize| format!("/nodes/2/with/value/{index}");
    let refused = checked(&after_a_start(&nodes, &edges, None)).unwrap_err();
    assert_eq!(
        refused,
        [
            found(&at(0), Rule::ReadNotAllowed, SECRET_ELSEWHERE),
            found(&at(1), Rule::ReadNotAllowed, EVENT_ELSEWHERE),
            found(&at(2), Rule::NoSource, &no_source("nothing")),
            found(&at(3), Rule::NotAnAncestor, &no_path("later")),
            found(&at(4), Rule::NotAnAncestor, &no_path("b")),
            found(&at(5), Rule::UnknownReference, &no_field("outputs")),
            found(&at(6), Rule::UnknownReference, &no_run_key("deep")),
            found(&at(7), Rule::UnknownReference, &no_node("ghost")),
            found(&at(15), Rule::UnknownReference, &no_run_key("deep")),
        ]
    );
}

/// The output reads `input` and every node, and no other source (document §6, types §2.2).
///
/// Scenario: a start and a transform `later` after it; the output reads, each under its own
/// key, `now` (in a list), the run's id, the space, `event`, a secret, `input` and `later`.
///
/// Expected behavior:
/// - the document is refused at the reads of `now`, `run` and `space`, each naming its source,
///   at that of `event` and at that of the secret, in the order written;
/// - nothing of `input` and `later`.
#[test]
fn the_output_reads_the_input_and_the_nodes_alone() {
    let output = json!({
        "now": [expr("now")],
        "run": expr("run.id"),
        "space": expr("space"),
        "event": expr("event.id"),
        "secret": expr("secrets.key"),
        "input": expr("input.n"),
        "later": expr("steps.later.output")
    });
    let nodes = [transform("later", &json!(1))];
    let document = after_a_start(&nodes, &[edge("start", "later")], Some(output));
    assert_eq!(
        checked(&document).unwrap_err(),
        [
            found(
                "/output/now/0",
                Rule::ReadNotAllowed,
                &not_for_the_output("now")
            ),
            found(
                "/output/run",
                Rule::ReadNotAllowed,
                &not_for_the_output("run")
            ),
            found(
                "/output/space",
                Rule::ReadNotAllowed,
                &not_for_the_output("space")
            ),
            found("/output/event", Rule::ReadNotAllowed, EVENT_ELSEWHERE),
            found("/output/secret", Rule::ReadNotAllowed, SECRET_ELSEWHERE),
        ]
    );
}

/// A trigger's `input_mapping` reads `event` and no other source (document §5, §7 item 14):
/// each other read is refused at the mapping's position, or at that of the expression in it.
///
/// Scenario: a trigger whose `input_mapping` is the expression `input.n`; one whose mapping is
/// an object that reads, each under its own key, `steps`, `space`, `secrets`, `run`, `now` and
/// `input`, beside an `order` that reads `event.id`; and one whose mapping is `event.id` alone;
/// each with a transform `t` after it.
///
/// Expected behavior:
/// - the first is refused at `/nodes/0/with/input_mapping`, which reads `input`;
/// - the second with the six reads, each at `/nodes/0/with/input_mapping/<key>` and naming its
///   source, in the order written, and nothing of `order`;
/// - the third is taken.
#[test]
fn a_trigger_s_mapping_reads_event_alone() {
    let starting = |mapping: Value| {
        json!({
            "kinegraph": 1,
            "name": "reads",
            "nodes": [
                {"id": "start", "kind": "on_start@1", "with": {"input_mapping": mapping}},
                transform("t", &json!(1))
            ],
            "edges": [edge("start", "t")]
        })
    };
    let at = "/nodes/0/with/input_mapping";
    assert_eq!(
        checked(&starting(expr("input.n"))).unwrap_err(),
        [found(at, Rule::ReadNotAllowed, &not_event("input"))]
    );
    let object = starting(json!({
        "steps": expr("steps.t.output"),
        "space": expr("space"),
        "secrets": expr("secrets.key"),
        "run": expr("run.id"),
        "order": expr("event.id"),
        "now": expr("now"),
        "input": expr("input.n")
    }));
    let sources = ["steps", "space", "secrets", "run", "now", "input"];
    let expected: Vec<_> = (sources.iter())
        .map(|source| {
            found(
                &format!("{at}/{source}"),
                Rule::ReadNotAllowed,
                &not_event(source),
            )
        })
        .collect();
    assert_eq!(checked(&object).unwrap_err(), expected);
    assert!(checked(&starting(expr("event.id"))).is_ok());
}
