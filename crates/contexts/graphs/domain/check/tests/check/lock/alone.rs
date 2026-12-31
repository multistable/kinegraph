// SPDX-License-Identifier: Apache-2.0
//! A manifest judged alone, as a deployment gives one (deployments §2): judged as a lock file
//! judges each in its list, its findings pointing into the manifest, with its kind and version
//! where both are written in their forms; and the lock file of manifests so judged, which holds
//! each kind and version once (manifest §5).

use graphs::{KindAndVersion, KindName, KindVersion, Rule};
use kinegraph_check::{LockFile, Manifest, ManifestFindings, check_manifest, parse};
use serde_json::{Value, json};

use super::{checked, lock_file, pack, pick, refund};
use crate::document::{Found, changed, checked_beside, document, found};

/// What refuses a manifest judged alone: its kind and version as written, and its findings,
/// each as its `at`, its rule and its message.
type Refused = (Option<String>, Vec<Found>);

/// Returns the manifest that the check makes of `manifest`, written out and parsed and judged
/// alone, or what refuses it.
fn judged(manifest: &Value) -> Result<Manifest, Refused> {
    let parsed = parse(&manifest.to_string(), None).unwrap();
    check_manifest(&parsed).map_err(|ManifestFindings { kind, findings }| {
        let findings = findings
            .into_iter()
            .map(|finding| (finding.at.to_string(), finding.rule, finding.message))
            .collect();
        (kind.map(|kind| kind.0), findings)
    })
}

/// Returns the kind and version written `written`.
fn written(written: &str) -> KindAndVersion {
    KindAndVersion(written.to_owned())
}

/// Returns manifests that a lock file's tests refuse: the page's effect or process or the mounted
/// process, each with one change, and a manifest that is a text.
fn refused_manifests() -> Vec<Value> {
    let refused_effect = |at: &str, value: Option<Value>| changed(refund(), at, value);
    let refused_process = |at: &str, value: Option<Value>| changed(pick(), at, value);
    let refused_mounted = |at: &str, value: Option<Value>| changed(pack(), at, value);
    let mut refused = vec![
        refused_effect("/shape", Some(json!("agent"))),
        refused_effect("/shape", None),
        refused_effect("/kind", None),
        refused_effect("/kind", Some(json!("shop.re fund"))),
        refused_effect("/kind", Some(json!("refund"))),
        refused_effect("/version", Some(json!(""))),
        refused_effect("/x", Some(json!(1))),
        refused_effect("/manifest", Some(json!(2))),
        refused_effect("/description", Some(json!(7))),
        refused_effect("/config", Some(json!([]))),
        refused_effect("/ports/main", Some(json!([]))),
        refused_effect("/ports/main/schema", None),
        refused_effect("/examples", Some(json!({}))),
        refused_effect("/config/$ref", Some(json!("#/$defs/order"))),
        refused_process("/shape", Some(json!("agent"))),
        refused_process("/version", Some(json!(1))),
        refused_mounted("/timeout_seconds", None),
        refused_mounted("/node_ports", Some(json!({}))),
        refused_mounted("/ports/failed", Some(json!({}))),
        refused_mounted("/ports/packed/closes", Some(json!("yes"))),
        refused_mounted("/messages/hurry", Some(json!({"type": 5}))),
        refused_mounted("/examples/0/output", Some(json!({"parcel": 1}))),
    ];
    refused.push(json!("shop.refund@1"));
    refused
}

/// A manifest judged alone is taken as the one that a lock file of it holds.
///
/// Scenario: the page's effect and its process are each judged alone, and each is checked in a
/// lock file of both.
///
/// Expected behavior:
/// - each is taken, and is the manifest that the lock file holds of its kind and version;
/// - each gives its kind and version, written `name@version`.
#[test]
fn a_manifest_judged_alone_is_the_one_that_a_lock_file_holds() {
    let lock_file = checked(&lock_file()).unwrap();
    for (manifest, kind) in [(refund(), "shop.refund"), (pick(), "shop.pick")] {
        let manifest = judged(&manifest).unwrap();
        let held = lock_file.manifest(&KindName(kind.to_owned()), &KindVersion("1".to_owned()));
        assert_eq!(Some(&manifest), held);
        assert_eq!(manifest.kind_and_version(), written(&format!("{kind}@1")));
    }
}

/// A manifest judged alone and refused gives its kind and version beside its findings, which
/// point into the manifest; a kind of kinegraph's own among them.
///
/// Scenario: the page's effect is judged alone with a `description` that is a number, and with
/// its kind written `refund`, which has no namespace.
///
/// Expected behavior:
/// - the first is refused at `/description`, with its kind `shop.refund@1`;
/// - the second at `/kind`, with its kind `refund@1`.
#[test]
fn a_refused_manifest_judged_alone_gives_its_kind_beside_its_findings() {
    let described = changed(refund(), "/description", Some(json!(7)));
    let message = "This field holds text, and this value is not text.";
    let refused = (
        Some("shop.refund@1".to_owned()),
        vec![found("/description", Rule::WrongForm, message)],
    );
    assert_eq!(judged(&described).unwrap_err(), refused);
    let own = changed(refund(), "/kind", Some(json!("refund")));
    let message = "A lock file holds the manifests of kinds that have a namespace, and a kind with \
                   none is one of kinegraph's own, whose manifest the check carries.";
    let refused = (
        Some("refund@1".to_owned()),
        vec![found("/kind", Rule::OwnKindManifest, message)],
    );
    assert_eq!(judged(&own).unwrap_err(), refused);
}

/// A manifest whose kind or version is not written in its form is refused with no kind.
///
/// Scenario: the page's effect is judged alone with its kind left out, its kind written with a
/// space, and its version empty; and a manifest that is a text.
///
/// Expected behavior:
/// - each is refused with no kind, and with its one finding: at the manifest, at the kind, at
///   the version, and at the text.
#[test]
fn a_refused_manifest_with_no_kind_written_in_its_form_gives_none() {
    let left_out = "A manifest states \"kind\", and this one does not.";
    let spaced = "This is not a kind's name, which is a namespace and a dot, and then 1 to 128 of \
                  letters, digits, `_`, `.` and `-`.";
    let empty = "This is not a kind's version, which is 1 to 64 of letters, digits, `_`, `.` and \
                 `-`.";
    let text = "A manifest is an object, and this value is not one.";
    let cases = [
        (
            changed(refund(), "/kind", None),
            found("", Rule::FieldNotStated, left_out),
        ),
        (
            changed(refund(), "/kind", Some(json!("shop.re fund"))),
            found("/kind", Rule::NotAName, spaced),
        ),
        (
            changed(refund(), "/version", Some(json!(""))),
            found("/version", Rule::NotAName, empty),
        ),
        (json!("shop.refund@1"), found("", Rule::WrongForm, text)),
    ];
    for (manifest, finding) in cases {
        assert_eq!(judged(&manifest).unwrap_err(), (None, vec![finding]));
    }
}

/// A manifest is judged one way, alone or in a lock file.
///
/// Scenario: each manifest that a lock file's tests refuse is judged alone, and in a lock file
/// that lists it alone.
///
/// Expected behavior:
/// - each is refused both ways, with the same findings, the lock file's each pointing under
///   `/kinds/0` and the manifest's at the same place in the manifest.
#[test]
fn a_manifest_is_judged_one_way_alone_or_in_a_lock_file() {
    for manifest in refused_manifests() {
        let (_, alone) = judged(&manifest).unwrap_err();
        let listed = checked(&json!({"lock": 1, "kinds": [manifest]})).unwrap_err();
        let listed: Vec<Found> = listed
            .into_iter()
            .map(|(at, rule, message)| {
                (
                    at.strip_prefix("/kinds/0").unwrap().to_owned(),
                    rule,
                    message,
                )
            })
            .collect();
        assert_eq!(alone, listed, "{manifest}");
    }
}

/// The lock file of manifests judged alone is the one that a lock file listing them gives, and
/// a document checks beside it as beside that one.
///
/// Scenario: the page's effect, its process and its effect at version `2` are judged alone and
/// made a lock file; the lock file that lists the three is checked; the document whose last node
/// is a refund of `shop.refund@1` is checked beside each.
///
/// Expected behavior:
/// - each lock file holds each by its kind and version, and the manifest that the one holds of
///   each is the manifest that the other holds;
/// - the document gives one graph beside both.
#[test]
fn a_lock_file_of_manifests_judged_alone_is_the_one_that_lists_them() {
    let second = changed(refund(), "/version", Some(json!("2")));
    let manifests = [refund(), pick(), second];
    let judged_alone = manifests.iter().map(|manifest| judged(manifest).unwrap());
    let of = LockFile::of(judged_alone).unwrap();
    let listed = checked(&json!({"lock": 1, "kinds": manifests})).unwrap();
    for (kind, version) in [
        ("shop.refund", "1"),
        ("shop.pick", "1"),
        ("shop.refund", "2"),
    ] {
        let (kind, version) = (KindName(kind.to_owned()), KindVersion(version.to_owned()));
        let held = of.manifest(&kind, &version);
        assert!(held.is_some());
        assert_eq!(held, listed.manifest(&kind, &version));
    }
    let node = json!({
        "id": "done",
        "kind": "shop.refund@1",
        "join": "any_success",
        "with": {"order_id": {"$expr": "input.order_id"}, "cents": {"$expr": "input.cents"}}
    });
    let refunds = changed(document(), "/nodes/4", Some(node));
    let beside_of = checked_beside(&refunds, &of).unwrap();
    assert_eq!(beside_of, checked_beside(&refunds, &listed).unwrap());
}

/// Manifests of which two are given of one kind and version give no lock file, and each such
/// kind and version is named once.
///
/// Scenario: the page's process, then its effect, then its effect at version `2`, then its effect
/// again, its process again and its effect a third time are given: the process is given first,
/// and the effect's second stands before the process's second.
///
/// Expected behavior:
/// - no lock file: `shop.refund@1` and then `shop.pick@1` are named, each once, in the order in
///   which the second of each was given, which is neither the order of their names nor the order
///   in which each was first given; `shop.refund@2` is not named.
#[test]
fn two_manifests_of_one_kind_and_version_give_no_lock_file_and_are_named_once() {
    let second = changed(refund(), "/version", Some(json!("2")));
    let manifests = [pick(), refund(), second, refund(), pick(), refund()];
    let manifests = manifests.iter().map(|manifest| judged(manifest).unwrap());
    let named = LockFile::of(manifests).unwrap_err();
    assert_eq!(named, [written("shop.refund@1"), written("shop.pick@1")]);
}
