// SPDX-License-Identifier: Apache-2.0
//! A case's graph: the one that the check makes of its document beside its manifests.

use kinegraph_runner::{cases, graph_of};

/// Every case of the fixture gives its graph, and a document or a lock file that the check refuses gives none.
///
/// Scenario: each case's graph is asked for; then that of `thin_big`'s document with no manifest beside it, and with a manifest that is no JSON; then that of `two_waits`' document, which names no kind that the engine does not hold, beside a manifest that is a JSON object and no manifest.
///
/// Expected behavior:
/// - each case gives a graph, of the workflow that its document names;
/// - `thin_big`'s document with no manifest, which names a kind that the engine does not hold, gives none, and so does it with a manifest that is no JSON;
/// - `two_waits`' document, which the check takes with no manifest, gives none beside a lock file that the check refuses.
#[test]
fn each_case_gives_its_graph_and_a_refused_one_gives_none() {
    let cases = cases();
    for case in &cases {
        let document: serde_json::Value = serde_json::from_str(case.document).unwrap();
        let graph = case.graph().unwrap();
        assert_eq!(
            Some(graph.name().as_str()),
            document["name"].as_str(),
            "{}",
            case.name
        );
    }
    let case = |name: &str| (cases.iter()).find(|case| case.name == name).unwrap();
    let (thin, two_waits) = (case("thin_big"), case("two_waits"));
    assert!(graph_of(thin.document, &[]).is_none());
    assert!(graph_of(thin.document, &["not { JSON"]).is_none());
    assert!(graph_of(two_waits.document, &[]).is_some());
    assert!(graph_of(two_waits.document, &["{}"]).is_none());
}
