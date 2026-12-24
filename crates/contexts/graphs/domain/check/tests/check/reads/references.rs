// SPDX-License-Identifier: Apache-2.0
//! A reference names a node from which a path of edges leads to its reader (types §2.2, rule
//! 1; foundations L16): of a node, in each place that it reads from; of an edge's guard; and of
//! a predicate's subject, at the subject.

use graphs::Rule;
use std::collections::BTreeSet;

use proptest::prop_assert_eq;
use proptest::strategy::{Just, Strategy};
use proptest::test_runner::TestRunner;
use serde_json::{Value, json};

use super::{
    SECRET_ELSEWHERE, after_a_start, edge, expr, no_field, no_node, no_path, no_run_key, transform,
};
use crate::document::{checked, found};

/// A node reads a node before it wherever it reads: in its own guard, in a wait's
/// `duration_seconds`, and in its configuration; and an edge's guard reads the node that the
/// edge leaves and the nodes before that one, and not the node that it enters.
///
/// Scenario: a start, a transform `a`, a wait `w` after `a`, and a transform `z` after `w`;
/// `a`'s guard reads `z`; `w`'s `duration_seconds` reads `z` twice and `a`; the edge from `w` to `z`
/// has a guard that reads `w`, `a` and `z`, and the edge from the start to `a` one that reads
/// `a`.
///
/// Expected behavior:
/// - the document is refused at `a`'s guard and at `w`'s `duration_seconds`, each for `z` once, at
///   the edge from the start for `a`, which it enters, and at the edge from `w` for `z`;
/// - nothing of the reads of `a` by `w` and by the edge from `w`, nor of `w` by that edge.
#[test]
fn a_reference_names_a_node_before_its_reader_wherever_it_stands() {
    let mut a = transform("a", &json!(1));
    a["when"] = expr("steps.z.successful");
    let wait = json!({"id": "w", "kind": "wait@1", "with": {
        "duration_seconds": expr("steps.z.output.value + steps.z.output.value + steps.a.output.value")
    }});
    let guarded =
        |from: &str, to: &str, text: &str| json!({"from": from, "to": to, "when": expr(text)});
    let edges = [
        guarded("start", "a", "steps.a.successful"),
        edge("a", "w"),
        guarded(
            "w",
            "z",
            "steps.w.successful and steps.a.successful and steps.z.successful",
        ),
    ];
    let nodes = [a, wait, transform("z", &json!(1))];
    assert_eq!(
        checked(&after_a_start(&nodes, &edges, None)).unwrap_err(),
        [
            found("/nodes/1/when", Rule::NotAnAncestor, &no_path("z")),
            found(
                "/nodes/2/with/duration_seconds",
                Rule::NotAnAncestor,
                &no_path("z")
            ),
            found("/edges/0/when", Rule::NotAnAncestor, &no_path("a")),
            found("/edges/2/when", Rule::NotAnAncestor, &no_path("z")),
        ]
    );
}

/// A read is judged against the document's nodes only where each node's id was read, so that a
/// node whose id is refused is refused once, and not again at each read of it.
///
/// Scenario: a start, a transform `a` after it, which reads `` steps.`t t`.output ``, and a
/// transform whose id is `t t`, which is no name, and which no edge enters.
///
/// Expected behavior:
/// - the document is refused at that id alone.
#[test]
fn a_node_whose_id_is_refused_is_not_refused_again_where_it_is_read() {
    let nodes = [
        transform("a", &expr("steps.`t t`.output")),
        transform("t t", &json!(1)),
    ];
    let refused = checked(&after_a_start(&nodes, &[edge("start", "a")], None)).unwrap_err();
    let no_name = "This is not a name, which is one or more of letters, digits, `_` and `-`.";
    assert_eq!(refused, [found("/nodes/2/id", Rule::NotAName, no_name)]);
}

/// A fault in an edge silences no finding of a read that does not turn on the edges: a field
/// that a node is not read at, and a node that the document does not hold, are each judged
/// wherever every node's id was read; only whether a path leads from a node waits for every
/// edge.
///
/// Scenario: a start and a transform `a` after it, whose value reads `steps.start.outputs` and
/// `steps.ghost.output`; and an edge from `a` to `nowhere`, which no node is.
///
/// Expected behavior:
/// - the document is refused at the edge's end, at the first read for its field, and at the
///   second for the node that the document does not hold.
#[test]
fn a_fault_in_an_edge_silences_no_finding_that_does_not_turn_on_the_edges() {
    let nodes = [transform(
        "a",
        &json!([expr("steps.start.outputs"), expr("steps.ghost.output")]),
    )];
    let edges = [edge("start", "a"), edge("a", "nowhere")];
    let refused = checked(&after_a_start(&nodes, &edges, None)).unwrap_err();
    assert_eq!(
        refused,
        [
            found(
                "/nodes/1/with/value/0",
                Rule::UnknownReference,
                &no_field("outputs")
            ),
            found(
                "/nodes/1/with/value/1",
                Rule::UnknownReference,
                &no_node("ghost")
            ),
            found(
                "/edges/1/to",
                Rule::UnknownReference,
                "The document holds no node \"nowhere\"."
            ),
        ]
    );
}

/// A switch's guards read what its node may read, by an expression's reads or a predicate's
/// subjects, each refused at the expression, or at the subject that names what the node may
/// not read.
///
/// Scenario: a start and a switch `c` after it, with a transform after each of its ports,
/// whose five cases read: `input`, which it may, by an expression; a secret, by an expression;
/// `steps.ghost.output`, a node that the graph does not hold, by a predicate's subject;
/// `run.deep`, a key that the run does not have, by the second subject of an `and`; and a
/// secret, by the subject of a `not`.
///
/// Expected behavior:
/// - the document is refused with the last four: at the second case's guard, at the third's
///   subject, at the subject of the fourth's second condition and at that of the fifth's
///   condition.
#[test]
fn a_switch_s_guard_reads_only_what_its_node_may_read() {
    let cases = json!([
        {"port": "a", "when": expr("input.n > 1")},
        {"port": "b", "when": expr("secrets.k = 1")},
        {"port": "c", "when": {"op": "exists", "subject": "steps.ghost.output"}},
        {"port": "d", "when": {"op": "and", "conditions": [
            {"op": "exists", "subject": "input.n"},
            {"op": "exists", "subject": "run.deep"}
        ]}},
        {"port": "e", "when": {"op": "not", "condition": {"op": "exists", "subject": "secrets.k"}}}
    ]);
    let mut nodes = vec![json!({"id": "c", "kind": "switch@1", "with": {"cases": cases}})];
    let mut edges = vec![edge("start", "c")];
    for port in ["a", "b", "c", "d", "e"] {
        nodes.push(transform(&format!("after_{port}"), &json!(1)));
        edges.push(json!({"from": "c", "port": port, "to": format!("after_{port}")}));
    }
    let at = |case: usize| format!("/nodes/1/with/cases/{case}/when");
    assert_eq!(
        checked(&after_a_start(&nodes, &edges, None)).unwrap_err(),
        [
            found(&at(1), Rule::ReadNotAllowed, SECRET_ELSEWHERE),
            found(
                &format!("{}/subject", at(2)),
                Rule::UnknownReference,
                &no_node("ghost")
            ),
            found(
                &format!("{}/conditions/1/subject", at(3)),
                Rule::UnknownReference,
                &no_run_key("deep")
            ),
            found(
                &format!("{}/condition/subject", at(4)),
                Rule::ReadNotAllowed,
                SECRET_ELSEWHERE
            ),
        ]
    );
}

/// A graph of `count` transforms after a start, each entered by an edge from a node before it,
/// and by more where `more` says so, of which one reads another.
#[derive(Debug, Clone)]
struct Drawn {
    /// How many transforms follow the start.
    count: usize,
    /// For each transform, from 1, the node before it, from 0, that an edge from enters it.
    first: Vec<usize>,
    /// For each pair of nodes, the earlier first, whether an edge leads from one to the other.
    more: Vec<bool>,
    /// The transform that reads, from 1.
    reader: usize,
    /// The node that it reads, from 0.
    read: usize,
}

/// Returns the graphs of the property, of two transforms to six.
fn drawn() -> impl Strategy<Value = Drawn> {
    (2_usize..=6).prop_flat_map(|count| {
        let first: Vec<_> = (1..=count).map(|node| 0..node).collect();
        let pairs = count * (count + 1) / 2;
        (
            Just(count),
            first,
            proptest::collection::vec(proptest::bool::weighted(0.3), pairs),
            1..=count,
            0..=count,
        )
            .prop_map(|(count, first, more, reader, read)| Drawn {
                count,
                first,
                more,
                reader,
                read,
            })
    })
}

/// Returns the edges of `drawn`, each as its `from` and its `to`, once.
fn edges_of(drawn: &Drawn) -> BTreeSet<(usize, usize)> {
    let mut edges: BTreeSet<(usize, usize)> = (drawn.first.iter().enumerate())
        .map(|(index, from)| (*from, index + 1))
        .collect();
    let mut pair = 0;
    for to in 1..=drawn.count {
        for from in 0..to {
            if drawn.more.get(pair).copied().unwrap_or_default() {
                edges.insert((from, to));
            }
            pair += 1;
        }
    }
    edges
}

/// A reference is legal exactly where it names an ancestor of its reader (foundations L16,
/// types §2.2 rule 1).
///
/// Scenario: graphs drawn at random, of a start and two transforms to six, each transform
/// entered by an edge from a node before it and by more at random, each of more than one
/// in-edge joining by `all_done`; one transform's value reads one node, itself or any other.
///
/// Expected behavior:
/// - the document is taken where a path of edges leads from the node read to the reader;
/// - and else refused with one finding, at the reader's value, that no path leads from that node.
#[test]
fn a_reference_is_legal_exactly_where_it_names_an_ancestor() {
    TestRunner::default()
        .run(&drawn(), |drawn| {
            let edges = edges_of(&drawn);
            let id = |node: usize| {
                if node == 0 {
                    "start".to_owned()
                } else {
                    format!("t{node}")
                }
            };
            let nodes: Vec<Value> = (1..=drawn.count)
                .map(|node| {
                    let value = if node == drawn.reader {
                        expr(&format!("steps.{}.output", id(drawn.read)))
                    } else {
                        json!(1)
                    };
                    let mut written = transform(&id(node), &value);
                    if edges.iter().filter(|(_, to)| *to == node).count() > 1 {
                        written["join"] = json!("all_done");
                    }
                    written
                })
                .collect();
            let written: Vec<Value> = (edges.iter())
                .map(|(from, to)| edge(&id(*from), &id(*to)))
                .collect();
            let mut before = BTreeSet::new();
            let mut next = vec![drawn.reader];
            while let Some(node) = next.pop() {
                for (from, _) in edges.iter().filter(|(_, to)| *to == node) {
                    if before.insert(*from) {
                        next.push(*from);
                    }
                }
            }
            let checked = checked(&after_a_start(&nodes, &written, None)).err();
            let at = format!("/nodes/{}/with/value", drawn.reader);
            let expected = (!before.contains(&drawn.read))
                .then(|| vec![found(&at, Rule::NotAnAncestor, &no_path(&id(drawn.read)))]);
            prop_assert_eq!(checked, expected);
            Ok(())
        })
        .unwrap();
}
