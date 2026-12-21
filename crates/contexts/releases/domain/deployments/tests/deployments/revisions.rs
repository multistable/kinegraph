// SPDX-License-Identifier: Apache-2.0
//! A revision: a checked graph with the document that the check read, named by the digest of deployments §1.

use kinegraph_deployments::{NotItsDocument, Revision};
use serde_json::json;

use crate::{document, pay, revision, written};

/// A revision is named by the digest of an object of `document`, its document's digest, and `kinds`, the digest of each manifest by its kind and version; kinegraph's own kinds are no part of it.
///
/// Scenario: a document of a start and a node of `shop.pay@1`, beside that kind's manifest; and a document of a start alone. Each digest was worked out apart from the crate, as the SHA-256 of the canonical form that RFC 8785 writes.
///
/// Expected behavior:
/// - the first is named by the digest of `{"document": <the document's digest>, "kinds": {"shop.pay@1": <the manifest's digest>}}`;
/// - the second by that of `{"document": <its digest>, "kinds": {}}`, `on_start` being kinegraph's own;
/// - each is of the workflow `refunds`.
#[test]
fn a_revision_is_named_by_its_document_s_digest_and_its_kinds_manifests() {
    let paying = json!({
        "kinegraph": 1,
        "name": "refunds",
        "nodes": [{"id": "start", "kind": "on_start@1"}, {"id": "pay", "kind": "shop.pay@1"}],
        "edges": [{"from": "start", "to": "pay"}]
    });
    let starting = json!({"kinegraph": 1, "name": "refunds", "nodes": [{"id": "start", "kind": "on_start@1"}]});

    let (one, other) = (
        revision(&paying, &[pay("Pay an order.")]),
        revision(&starting, &[]),
    );

    assert_eq!(
        one.digest().as_str(),
        "sha256:c1b07d8ef7d756c4d069f1c31d56eb68a01f90464a34793223c51bca81086eda"
    );
    assert_eq!(
        other.digest().as_str(),
        "sha256:43e4c81ec2f0d233914e1d41704c4ee162a32fdbc5e1eec39957397650227c7c"
    );
    assert_eq!(
        (one.workflow().0.as_str(), other.workflow().0.as_str()),
        ("refunds", "refunds")
    );
}

/// A revision is made only of a graph and the document that the check made it of; a text of the same canonical form is that document.
///
/// Scenario: the graph of one document is given beside another document, beside the first written with its keys in reverse and its value as `1.0`, and beside a text that is no object.
///
/// Expected behavior:
/// - beside the other document and beside the text, no revision is made;
/// - beside the same document written another way, the revision is made, and its digest is that of the revision of the document as first written.
#[test]
fn a_document_that_is_not_the_graph_s_makes_no_revision() {
    let one = document("refunds", &json!(1));
    let parsed = check::parse(&one.to_string(), None).unwrap();
    let graph = check::check(&parsed, &check::LockFile::empty()).unwrap();
    let other = check::parse(&document("refunds", &json!(2)).to_string(), None).unwrap();
    let text = check::parse("\"refunds\"", None).unwrap();
    let mut reversed = serde_json::Map::new();
    for (key, value) in one.as_object().unwrap().iter().rev() {
        reversed.insert(key.clone(), value.clone());
    }
    let again = serde_json::Value::Object(reversed)
        .to_string()
        .replace("\"value\":1", "\"value\":1.0");
    let same = check::parse(&again, None).unwrap();

    assert_eq!(Revision::new(graph.clone(), &other), Err(NotItsDocument));
    assert_eq!(Revision::new(graph.clone(), &text), Err(NotItsDocument));
    assert_eq!(
        Revision::new(graph, &same).map(|made| made.digest().clone()),
        Ok(written(&one.to_string(), &[]).digest().clone())
    );
}
