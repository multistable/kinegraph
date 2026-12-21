// SPDX-License-Identifier: Apache-2.0
//! The digest of a value, of a graph's document and of a manifest: the SHA-256 of a canonical
//! form (document §1, manifest §5, deployments §1); a graph's manifests, those of the kinds that
//! its document names; and law 15's canonical form of a canonical form, read back by the check.

use graphs::Join;
use json_strategies::values;
use kinegraph_check::{Graph, LockFile, check, digest, parse};
use proptest::prop_assert_eq;
use proptest::test_runner::TestRunner;
use serde_json::{Value, json};

use crate::document::{changed, checked, checked_beside, document};
use crate::lock::{checked as lock_checked, pick, refund};

/// Returns the graph of `text`, a document's file, checked beside `lock_file`.
fn graph_of(text: &str, lock_file: &LockFile) -> Graph {
    check(&parse(text, None).unwrap(), lock_file).unwrap()
}

/// Returns the manifest of an effect of `kind` at `version`, of no configuration.
fn effect(kind: &str, version: &str) -> Value {
    json!({
        "manifest": 1,
        "kind": kind,
        "version": version,
        "shape": "effect",
        "description": "Do one thing.",
        "config": {"type": "object", "additionalProperties": false},
        "ports": {"main": {"schema": {"type": "object"}}}
    })
}

/// A value's digest is the SHA-256 of its canonical form, written `sha256:` and 64 lower-case
/// hexadecimal digits.
///
/// Scenario: the digest of an empty object, and of an object whose keys stand out of order and
/// that holds `1.0`, a text beyond ASCII, a line feed and an object inside a list.
///
/// Expected behavior:
/// - each is the SHA-256, as `shasum -a 256` gives it, of the canonical form: `{}`, and
///   `{"a":null,"b":[1,"é",{"c":0.5,"d":"\n"}]}` with the line feed escaped.
#[test]
fn the_digest_of_a_value_is_the_sha256_of_its_canonical_form() {
    assert_eq!(
        digest(&json!({})).as_str(),
        "sha256:44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a"
    );
    let value = json!({"b": [1.0, "é", {"d": "\n", "c": 0.5}], "a": null});
    assert_eq!(
        digest(&value).as_str(),
        "sha256:30a083cdbc7441e1affe3cb30492b69e5f54e54d8f75f7bbe60b8510504e5a67"
    );
}

/// Two files of one canonical form are one document, with one digest: the keys of an object in
/// another order, a number and a text written another way, and white space between (document
/// §1).
///
/// Scenario: the document of the four kinds is written compactly; and again, pretty, its
/// first object's keys in reverse, the wait's length written `86400.0`, and its name's first
/// letter as the escape `\u0072`.
///
/// Expected behavior:
/// - both are graphs of one digest, the digest of the document's value.
#[test]
fn two_files_of_one_canonical_form_have_one_digest() {
    let compact = document().to_string();
    let mut reversed = serde_json::Map::new();
    for (key, value) in document().as_object().unwrap().iter().rev() {
        reversed.insert(key.clone(), value.clone());
    }
    let pretty = serde_json::to_string_pretty(&Value::Object(reversed))
        .unwrap()
        .replace("86400", "86400.0")
        .replace("\"refunds\"", "\"\\u0072efunds\"");
    assert_ne!(compact, pretty);
    let (one, other) = (
        graph_of(&compact, &LockFile::empty()),
        graph_of(&pretty, &LockFile::empty()),
    );
    assert_eq!(one.digest(), other.digest());
    assert_eq!(one.digest(), &digest(&document()));
}

/// The order of `nodes` is part of what a document means, and of its digest (document §1).
///
/// Scenario: the document of the four kinds, and the same with its wait and its last
/// transform in each other's place.
///
/// Expected behavior:
/// - both are graphs, of two digests.
#[test]
fn the_order_of_nodes_is_in_a_document_s_digest() {
    let nodes = document()["nodes"].as_array().unwrap().clone();
    let swapped = changed(document(), "/nodes/3", Some(nodes[4].clone()));
    let swapped = changed(swapped, "/nodes/4", Some(nodes[3].clone()));
    let (one, other) = (checked(&document()).unwrap(), checked(&swapped).unwrap());
    assert_ne!(one.digest(), other.digest());
}

/// A field that is left out is not filled in: a document that writes a default and one that
/// leaves it out are two documents, of two digests (document §1).
///
/// Scenario: the document of the four kinds, and the same whose transform `amount` writes
/// `join: all_success`, which it leaves out.
///
/// Expected behavior:
/// - both are graphs, whose `amount` has the join `all_success`, of two digests.
#[test]
fn a_default_written_and_left_out_are_two_digests() {
    let written = changed(document(), "/nodes/1/join", Some(json!("all_success")));
    let (one, other) = (checked(&document()).unwrap(), checked(&written).unwrap());
    let amount = |graph: &Graph| {
        graph
            .node(&graphs::Name("amount".to_owned()))
            .unwrap()
            .join()
    };
    assert_eq!(
        (amount(&one), amount(&other)),
        (Join::AllSuccess, Join::AllSuccess)
    );
    assert_ne!(one.digest(), other.digest());
}

/// What a graph does not keep is in its digest all the same: the digest is of the document as
/// written (document §1).
///
/// Scenario: the document of the four kinds, against the same with a `description`; with a
/// `label` on its transform `amount`; and with `"messages": []`, each alone.
///
/// Expected behavior:
/// - each is a graph, of a digest other than the document's.
#[test]
fn what_a_graph_does_not_keep_is_in_its_digest() {
    let plain = checked(&document()).unwrap();
    for (at, value) in [
        ("/description", json!("Refund an order.")),
        ("/nodes/1/label", json!("Amount")),
        ("/messages", json!([])),
    ] {
        let other = checked(&changed(document(), at, Some(value))).unwrap();
        assert_ne!(plain.digest(), other.digest(), "{at}");
    }
}

/// A manifest's digest is the SHA-256 of its canonical form, of the manifest as written
/// (manifest §5).
///
/// Scenario: a lock file of the refund's manifest; one whose manifest writes its keys in reverse;
/// and one whose manifest has another description.
///
/// Expected behavior:
/// - the first two give the refund's manifest one digest, the digest of its value;
/// - the third gives it another.
#[test]
fn a_manifest_s_digest_is_of_it_as_written() {
    let digest_in = |manifest: Value| {
        let lock_file = lock_checked(&json!({"lock": 1, "kinds": [manifest]})).unwrap();
        let kind = graphs::KindName("shop.refund".to_owned());
        let version = graphs::KindVersion("1".to_owned());
        lock_file
            .manifest(&kind, &version)
            .unwrap()
            .digest()
            .clone()
    };
    let mut reversed = serde_json::Map::new();
    for (key, value) in refund().as_object().unwrap().iter().rev() {
        reversed.insert(key.clone(), value.clone());
    }
    assert_eq!(digest_in(refund()), digest(&refund()));
    assert_eq!(digest_in(Value::Object(reversed)), digest(&refund()));
    let described = changed(refund(), "/description", Some(json!("Refund an order.")));
    assert_ne!(digest_in(described), digest(&refund()));
}

/// A graph gives the manifests of the kinds that its document names and that are not
/// kinegraph's own, each once, by kind and then by version, each with its digest
/// (deployments §1).
///
/// Scenario: a document of a start, a node of `shop.zeta@1`, two of `shop.alpha@2` and one of
/// `shop.alpha@10`, in that order, beside a lock file that holds those three manifests, the
/// refund's and the process's.
///
/// Expected behavior:
/// - the graph gives three manifests: `shop.alpha@10`, `shop.alpha@2` and `shop.zeta@1`, the
///   versions compared as text, each with its own digest; neither the refund's nor the
///   process's.
#[test]
fn a_graph_gives_the_manifests_of_the_kinds_that_its_document_names() {
    let (zeta, alpha, tenth) = (
        effect("shop.zeta", "1"),
        effect("shop.alpha", "2"),
        effect("shop.alpha", "10"),
    );
    let kinds = json!([zeta, alpha, tenth, refund(), pick()]);
    let lock_file = lock_checked(&json!({"lock": 1, "kinds": kinds})).unwrap();
    let node = |id: &str, kind: &str| json!({"id": id, "kind": kind});
    let document = json!({
        "kinegraph": 1,
        "name": "kinds",
        "nodes": [
            node("start", "on_start@1"),
            node("z", "shop.zeta@1"),
            node("a", "shop.alpha@2"),
            node("again", "shop.alpha@2"),
            node("ten", "shop.alpha@10")
        ],
        "edges": [
            {"from": "start", "to": "z"},
            {"from": "z", "to": "a"},
            {"from": "a", "to": "again"},
            {"from": "again", "to": "ten"}
        ]
    });
    let graph = checked_beside(&document, &lock_file).unwrap();
    let given: Vec<(&str, &str, &graphs::Digest)> = graph
        .manifests()
        .iter()
        .map(|manifest| {
            (
                manifest.kind().0.as_str(),
                manifest.version().0.as_str(),
                manifest.digest(),
            )
        })
        .collect();
    let (tenth, alpha, zeta) = (digest(&tenth), digest(&alpha), digest(&zeta));
    assert_eq!(
        given,
        [
            ("shop.alpha", "10", &tenth),
            ("shop.alpha", "2", &alpha),
            ("shop.zeta", "1", &zeta)
        ]
    );
}

/// The canonical form of a canonical form is itself, through the check's own reading (law 15):
/// a canonical form that the check parses is written again as the same bytes, so the digest of
/// what the check read is the digest of what was written.
///
/// Scenario: 256 generated values are each written in their canonical form, the form is parsed
/// by the check as a file's, and what was parsed is written in its canonical form again.
///
/// Expected behavior:
/// - each form is parsed;
/// - the second writing is the first, byte for byte, and the two have one digest.
#[test]
fn a_canonical_form_read_back_by_the_check_is_written_the_same() {
    TestRunner::default()
        .run(&values(), |value| {
            let form = canonical::canonical(&value).unwrap();
            let text = String::from_utf8(form.clone()).unwrap();
            let read = parse(&text, None).unwrap();
            prop_assert_eq!(&canonical::canonical(read.value()).unwrap(), &form);
            prop_assert_eq!(digest(read.value()), digest(&value));
            Ok(())
        })
        .unwrap();
}
