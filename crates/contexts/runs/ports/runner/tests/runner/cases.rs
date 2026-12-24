// SPDX-License-Identifier: Apache-2.0
//! A case's graph: the one that the check makes of its document beside its manifests.

use kinegraph_runner::{Case, cases};

/// Every case of the fixture gives its graph, and a case whose manifests the check refuses gives none.
///
/// Scenario: each case's graph is asked for; then that of `thin_big` with no manifest beside its document, and with a manifest that is no JSON.
///
/// Expected behavior:
/// - each case gives a graph, of the workflow that its document names;
/// - `thin_big` with no manifest, whose document names a kind that the engine does not hold, gives none, and so does it with a manifest that is no JSON.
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
    let thin = (cases.iter()).find(|case| case.name == "thin_big").unwrap();
    let with = |manifests: &'static [&'static str]| Case {
        manifests,
        ..thin.clone()
    };
    assert!(with(&[]).graph().is_none());
    assert!(with(&["not { JSON"]).graph().is_none());
}
