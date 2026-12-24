// SPDX-License-Identifier: Apache-2.0
//! A call at the whole of what an expression is given, by the rule of what it reads: a function that it names by any name but the function's own may take that whole, which is a read that names no source (document §4, §7).

use graphs::Rule;
use kinegraph_check::{LockFile, check, parse};
use serde_json::json;

/// Returns the rule of each finding that the check makes of a document whose start leads to a transform whose value is the expression `text`.
fn ruled(text: &str) -> Vec<Rule> {
    let document = json!({
        "kinegraph": 1,
        "name": "example",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "next", "kind": "transform@1", "with": {"value": {"$expr": text}}},
        ],
        "edges": [{"from": "start", "to": "next"}],
    });
    let parsed = parse(&document.to_string(), None).unwrap();
    let found = check(&parsed, &LockFile::empty()).unwrap_err();
    found.into_iter().map(|finding| finding.rule).collect()
}

/// A call at the whole that names its function by a variable names no source, since the check follows no other name to its function and so cannot tell whether the call takes the whole; so does a read of the whole alone.
///
/// Scenario: a transform's value is `($f := $string; $f())`, which binds `$string` to `$f` and calls it at the whole; then `$`, the whole alone.
///
/// Expected behavior:
/// - each has one finding, `no_source`.
#[test]
fn a_call_at_the_whole_by_another_name_names_no_source() {
    assert_eq!(ruled("($f := $string; $f())"), [Rule::NoSource]);
    assert_eq!(ruled("$"), [Rule::NoSource]);
}
