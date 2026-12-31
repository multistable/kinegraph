// SPDX-License-Identifier: Apache-2.0
//! What a document's output reads of a receive and of its region (types §2.2, rules 1 and 4): the
//! nodes of the root region, and of a receive nothing that it emitted.

use graphs::Rule;
use serde_json::json;

use super::{found_of, found_with, nudged};
use crate::document::{changed, found};
use crate::reads::{edge, expr, transform};

/// The output names one firing of a node, so it reads none of the fields of a node of a receive's
/// region, which fires once for each message, and reads a node of the root region (types §2.2, rule
/// 1).
///
/// Scenario: a document whose receive `asked` leads to `told`, and `told` to `last`, which `sent`,
/// after the start, leads to too. Its output reads what `sent` emitted; what `told` emitted; whether
/// `told` succeeded; and what `last` emitted.
///
/// Expected behavior:
/// - the read of `sent` is taken;
/// - each other is refused at it, and names the node and the receive.
#[test]
fn the_output_reads_no_node_of_a_receive_s_region() {
    let last =
        json!({"id": "last", "kind": "transform@1", "join": "any_success", "with": {"value": 1}});
    let document = changed(nudged(), "/nodes/4", Some(last));
    let document = changed(document, "/edges/2", Some(edge("told", "last")));
    let document = changed(document, "/edges/3", Some(edge("sent", "last")));
    let output = |text: &str| found_of(&changed(document.clone(), "/output", Some(expr(text))));
    assert_eq!(output("steps.sent.output.value"), []);
    for (node, text) in [
        ("told", "steps.told.output.value"),
        ("told", "steps.told.successful"),
        ("last", "steps.last.output.value"),
    ] {
        let says = format!(
            "The output reads a node that fires at most once, and \"{node}\" fires once for each \
             message of the receive \"asked\"."
        );
        assert_eq!(
            output(text),
            [found("/output", Rule::ReadNotAllowed, &says)],
            "{text}"
        );
    }
}

/// The output reads nothing that a receive emitted: each message is a token with a tag of its own,
/// and under the root tag a read gives nothing of a port that makes tags (types §2.2, rule 4). A node
/// after the receive reads it.
///
/// Scenario: a document whose output reads, under the key `by`, what the receive `asked` emitted; and
/// one whose node `told`, after `asked`, reads that, with an output that reads the start's.
///
/// Expected behavior:
/// - the first is refused at `/output/by`, and names the receive;
/// - the second is taken.
#[test]
fn the_output_reads_nothing_that_a_receive_emitted() {
    let says = "The receive \"asked\" emits each message apart, for the nodes after it, and the \
                output reads none of them.";
    let output = json!({"by": expr("steps.asked.output.by")});
    assert_eq!(
        found_with("/output", Some(output)),
        [found("/output/by", Rule::ReadNotAllowed, says)]
    );
    let output = json!({"at": expr("steps.start.output.matched_at")});
    let told = transform("told", &expr("steps.asked.output"));
    let document = changed(nudged(), "/nodes/3", Some(told));
    assert_eq!(found_of(&changed(document, "/output", Some(output))), []);
}
