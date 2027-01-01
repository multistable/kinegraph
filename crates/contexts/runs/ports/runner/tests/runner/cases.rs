// SPDX-License-Identifier: Apache-2.0
//! A case's graph, the one that the check makes of its document beside its manifests; and a case found by its name.

use kinegraph_runner::{case, cases, graph_of, message_cases};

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
    for case in cases().iter().chain(&message_cases()) {
        let document: serde_json::Value = serde_json::from_str(case.document).unwrap();
        let graph = case.graph().unwrap();
        assert_eq!(
            Some(graph.name().as_str()),
            document["name"].as_str(),
            "{}",
            case.name
        );
    }
    let (thin, two_waits) = (case("thin_big").unwrap(), case("two_waits").unwrap());
    assert!(graph_of(thin.document, &[]).is_none());
    assert!(graph_of(thin.document, &["not { JSON"]).is_none());
    assert!(graph_of(two_waits.document, &[]).is_some());
    assert!(graph_of(two_waits.document, &["{}"]).is_none());
}

/// Each case is found by its own name, and a name that no case has finds none.
///
/// Scenario: each case of the suite is asked for by its name; then a name that no case has, `no_such_case`; then `thin`, which begins a case's name, and `thin_big_more`, a case's name with more after it.
///
/// Expected behavior:
/// - each name gives the case of that name, with its document;
/// - `no_such_case` gives none;
/// - `thin` and `thin_big_more` give none, for a case is found by its whole name alone.
#[test]
fn each_case_is_found_by_its_name_and_a_name_that_no_case_has_finds_none() {
    for listed in cases().into_iter().chain(message_cases()) {
        let found = case(listed.name).map(|found| (found.name, found.document));
        assert_eq!(found, Some((listed.name, listed.document)));
    }
    assert!(case("no_such_case").is_none());
    assert!(case("thin").is_none());
    assert!(case("thin_big_more").is_none());
}
