// SPDX-License-Identifier: Apache-2.0
//! The findings of a document, each located in its file, in the order of the places that they
//! point at as the file writes them, and then by message as text (types §3), whichever judgment
//! made each first.

use graphs::Rule;
use kinegraph_check::{LockFile, check, parse};

use crate::parsing::{FILE, finding};

/// A document's findings stand as the file writes what they point at, and two at one place by
/// their messages as text.
///
/// Scenario: a document whose switch writes no configuration and no edge enters it, whose wait
/// no edge enters, and whose one edge enters a node that is not there, is checked as a file's.
///
/// Expected behavior:
/// - the switch's two findings come first, at line 4, column 3, the one that opens "No edge"
///   before the one of its configuration, though the configuration was judged first;
/// - then the wait's, at line 5, and last the edge's `to`, at line 8, column 21, though the
///   edge was judged before the nodes that nothing enters.
#[test]
fn a_document_s_findings_stand_as_the_file_writes_them() {
    let text = "{\"kinegraph\": 1, \"name\": \"refunds\",\n \"nodes\": [\n  \
                {\"id\": \"start\", \"kind\": \"on_start@1\"},\n  \
                {\"id\": \"route\", \"kind\": \"switch@1\"},\n  \
                {\"id\": \"hold\", \"kind\": \"wait@1\", \"with\": {\"duration_seconds\": 5}}\n ],\n \
                \"edges\": [\n  {\"from\": \"start\", \"to\": \"nowhere\"}\n ]}";
    let parsed = parse(text, Some(FILE)).unwrap();
    let entered = "No edge enters this node, and every node but a trigger and a receive has one.";
    let cases = "The configuration of a switch states \"cases\", and this one does not.";
    let expected = [
        finding("/nodes/1", 4, 3, Rule::NoInEdge, entered),
        finding("/nodes/1", 4, 3, Rule::FieldNotStated, cases),
        finding("/nodes/2", 5, 3, Rule::NoInEdge, entered),
        finding(
            "/edges/0/to",
            8,
            21,
            Rule::UnknownReference,
            "The document holds no node \"nowhere\".",
        ),
    ];
    assert_eq!(check(&parsed, &LockFile::empty()).unwrap_err(), expected);
}
