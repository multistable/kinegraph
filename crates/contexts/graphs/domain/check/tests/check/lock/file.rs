// SPDX-License-Identifier: Apache-2.0
//! The lock file itself (manifest §5, §7): an object of `lock`, which is `1`, and `kinds`, a
//! list of manifests in any order, one for each kind and version; each manifest's shape, kind
//! and version, and a kind with a namespace; and of the manifest of a process that takes turns or of a trigger, those
//! three alone.

use graphs::{KindName, KindVersion, Rule};
use kinegraph_check::LockFile;
use serde_json::{Value, json};

use super::{checked, lock_file, pick, refund, refused, refused_with, taken_with};
use crate::document::{changed, found};

/// Returns the kind's name `name` and its version `version`.
fn kind(name: &str, version: &str) -> (KindName, KindVersion) {
    (KindName(name.to_owned()), KindVersion(version.to_owned()))
}

/// A lock file holds each of its manifests by its kind and version, whatever order its list
/// stands in, and a project of no kinds of its own has the lock file that holds none.
///
/// Scenario: the lock file of the page's effect and process is checked, and so is one that
/// lists them the other way round; the one of a project of no kinds is made.
///
/// Expected behavior:
/// - each lock file gives the manifest of `shop.refund@1` and of `shop.pick@1`, each with its
///   kind and version, and none of `shop.refund@2`;
/// - the lock file of no kinds gives none.
#[test]
fn a_lock_file_holds_each_manifest_by_its_kind_and_version_in_any_order() {
    let reversed = json!({"lock": 1, "kinds": [pick(), refund()]});
    for lock_file in [lock_file(), reversed] {
        let lock_file = checked(&lock_file).unwrap();
        for (name, version) in [("shop.refund", "1"), ("shop.pick", "1")] {
            let (name, version) = kind(name, version);
            let manifest = lock_file.manifest(&name, &version).unwrap();
            assert_eq!((manifest.kind(), manifest.version()), (&name, &version));
        }
        let (name, version) = kind("shop.refund", "2");
        assert!(lock_file.manifest(&name, &version).is_none());
    }
    let (name, version) = kind("shop.refund", "1");
    assert!(LockFile::empty().manifest(&name, &version).is_none());
}

/// A lock file is an object of `lock`, the number 1, and `kinds`, a list of manifests, and of
/// no other field.
///
/// Scenario: a lock file that is a list; one with a field `x`; one whose `lock` is 2, `"1"`,
/// `1.0`, or left out; one whose `kinds` is left out or an object; and one whose first
/// manifest is a text.
///
/// Expected behavior:
/// - each is refused with its one finding, at the value or field that is wrong, or at the lock
///   file where a field is left out;
/// - `lock` written `1.0` is taken, since `1` and `1.0` are the same value (types §2.6).
#[test]
fn a_lock_file_is_an_object_of_lock_1_and_a_list_of_kinds() {
    let message = "A lock file is an object, and this value is not one.";
    assert_eq!(refused(&json!([])), [found("", Rule::WrongForm, message)]);
    let message = "A lock file takes no field \"x\".";
    assert_eq!(
        refused_with("/x", Some(json!(1))),
        [found("/x", Rule::FieldNotTaken, message)]
    );
    let message = "This format is at version 1, and the lock file states another.";
    for version in [json!(2), json!("1")] {
        assert_eq!(
            refused_with("/lock", Some(version)),
            [found("/lock", Rule::WrongFormatVersion, message)]
        );
    }
    assert!(taken_with("/lock", Some(json!(1.0))));
    let message = "A lock file states \"lock\", and this one does not.";
    assert_eq!(
        refused_with("/lock", None),
        [found("", Rule::FieldNotStated, message)]
    );
    let message = "A lock file states \"kinds\", and this one does not.";
    assert_eq!(
        refused_with("/kinds", None),
        [found("", Rule::FieldNotStated, message)]
    );
    let message = "This field holds a list, and this value is not one.";
    assert_eq!(
        refused_with("/kinds", Some(json!({}))),
        [found("/kinds", Rule::WrongForm, message)]
    );
    let message = "A manifest is an object, and this value is not one.";
    let refused = refused_with("/kinds/0", Some(json!("shop.refund@1")));
    assert_eq!(refused, [found("/kinds/0", Rule::WrongForm, message)]);
}

/// A lock file holds one manifest for each kind and version, and a second is refused where it
/// stands.
///
/// Scenario: the page's effect is listed a third time, after the process; listed a third time
/// with a shape of no name; and, in a lock file that is taken, a manifest of the effect at
/// version `2` stands beside the first.
///
/// Expected behavior:
/// - one finding, at the third manifest, which names the kind and version;
/// - where its shape has no name, that finding too, beside the one at its shape;
/// - the effect at two versions is taken.
#[test]
fn a_second_manifest_of_one_kind_and_version_is_refused_at_the_second() {
    let message = "The lock file holds a manifest of \"shop.refund@1\" before this one, and it \
                   holds one manifest for each kind and version.";
    let refused = refused_with("/kinds/2", Some(refund()));
    assert_eq!(refused, [found("/kinds/2", Rule::StatedTwice, message)]);
    let unnamed = changed(refund(), "/shape", Some(json!("agent")));
    let shape = "\"shape\" is one of effect, process, trigger, and this value is none of them.";
    assert_eq!(
        refused_with("/kinds/2", Some(unnamed)),
        [
            found("/kinds/2", Rule::StatedTwice, message),
            found("/kinds/2/shape", Rule::NotOneOf, shape)
        ]
    );
    let second = changed(refund(), "/version", Some(json!("2")));
    assert!(taken_with("/kinds/2", Some(second)));
}

/// A manifest states its shape, one of three, and its kind and version as a document writes
/// them, its kind with a namespace.
///
/// Scenario: the effect's shape is `agent`, or left out; its kind is left out, written with a
/// space, or `refund`, which has no namespace; its version is empty.
///
/// Expected behavior:
/// - each has its one finding: at the shape, which lists the three; at the manifest, which
///   names the field left out; at the kind, which says what a kind's name is or that a lock file
///   holds kinds with a namespace alone; at the version.
#[test]
fn a_manifest_states_its_shape_and_its_kind_with_a_namespace_and_version() {
    let message = "\"shape\" is one of effect, process, trigger, and this value is none of them.";
    let shape = refused_with("/kinds/0/shape", Some(json!("agent")));
    assert_eq!(shape, [found("/kinds/0/shape", Rule::NotOneOf, message)]);
    let message = "A manifest states \"shape\", and this one does not.";
    assert_eq!(
        refused_with("/kinds/0/shape", None),
        [found("/kinds/0", Rule::FieldNotStated, message)]
    );
    let message = "A manifest states \"kind\", and this one does not.";
    assert_eq!(
        refused_with("/kinds/0/kind", None),
        [found("/kinds/0", Rule::FieldNotStated, message)]
    );
    let message = "This is not a kind's name, which is a namespace and a dot, and then 1 to 128 \
                   of letters, digits, `_`, `.` and `-`.";
    let spaced = refused_with("/kinds/0/kind", Some(json!("shop.re fund")));
    assert_eq!(spaced, [found("/kinds/0/kind", Rule::NotAName, message)]);
    let message = "A lock file holds the manifests of kinds that have a namespace, and a kind with \
                   none is one of kinegraph's own, whose manifest the check carries.";
    let own = refused_with("/kinds/0/kind", Some(json!("refund")));
    assert_eq!(
        own,
        [found("/kinds/0/kind", Rule::OwnKindManifest, message)]
    );
    let message = "This is not a kind's version, which is 1 to 64 of letters, digits, `_`, `.` \
                   and `-`.";
    let version = refused_with("/kinds/0/version", Some(json!("")));
    assert_eq!(
        version,
        [found("/kinds/0/version", Rule::NotAName, message)]
    );
}

/// Of the manifest of a process that takes turns, one that names no `runner`, and of a trigger's,
/// the shape, the kind and the version are read, and nothing else.
///
/// Scenario: the page's process, which takes turns, holds a field `x` and states `manifest` 2; a trigger's
/// manifest of `tickets.ticket_opened@3` holds its shape, kind and version and a field `x`.
///
/// Expected behavior:
/// - the lock file of both is taken, and gives each manifest by its kind and version.
#[test]
fn of_a_process_that_takes_turns_and_a_trigger_the_shape_kind_and_version_alone_are_read() {
    let process = changed(pick(), "/x", Some(json!(1)));
    let process = changed(process, "/manifest", Some(json!(2)));
    let trigger =
        json!({"shape": "trigger", "kind": "tickets.ticket_opened", "version": "3", "x": 1});
    let lock_file: Value = json!({"lock": 1, "kinds": [process, trigger]});
    let lock_file = checked(&lock_file).unwrap();
    for (name, version) in [("shop.pick", "1"), ("tickets.ticket_opened", "3")] {
        let (name, version) = kind(name, version);
        assert!(lock_file.manifest(&name, &version).is_some());
    }
}
