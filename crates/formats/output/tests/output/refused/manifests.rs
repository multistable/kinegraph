// SPDX-License-Identifier: Apache-2.0
//! Manifests of the three shapes and a lock file, planted with one fault each.

use serde_json::{Value, json};

use super::{passed, planted};
use crate::schemas::File;

/// A manifest of an effect that passes.
pub(super) fn effect() -> Value {
    json!({
        "manifest": 1, "kind": "shop.refund", "version": "1", "shape": "effect",
        "description": "Refund an order.", "config": {"type": "object"},
        "ports": {"main": {"schema": {"type": "object"}}}
    })
}

/// A manifest of a process that passes.
pub(super) fn process() -> Value {
    json!({
        "manifest": 1, "kind": "shop.pick", "version": "1", "shape": "process",
        "description": "Wait for a pick.", "config": {"type": "object"},
        "ports": {"picked": {"closes": true, "schema": {"type": "object"}}},
        "state": {"type": "object"}
    })
}

/// A manifest of a kind of event that passes.
pub(super) fn trigger() -> Value {
    json!({
        "manifest": 1, "kind": "tickets.ticket_opened", "version": "3", "shape": "trigger",
        "description": "A ticket was opened.", "config": {"type": "object"}, "event": {"type": "object"}
    })
}

/// Asserts that `base` passes the manifest's schema, and that no case of it does.
fn assert_manifest_refuses(base: &Value, cases: &[(&str, &str, &str, Value)]) {
    assert_eq!(File::Manifest.complaints(base), Ok(Vec::new()));
    assert_eq!(passed(File::Manifest, base, cases), Ok(Vec::new()));
}

/// A manifest's schema refuses what an effect does not take, and each field and form that the manifest page does not allow.
///
/// Scenario: a manifest of an effect that passes is planted with one fault at a time.
///
/// Expected behavior:
/// - the manifest without a fault passes;
/// - each of the planted manifests is refused, among them one that keeps a state, one whose port closes, and one whose config schema is no object.
#[test]
fn an_effect_with_a_fault_is_refused() {
    let cases = [
        ("another version of the format", "", "manifest", json!(2)),
        (
            "a shape that is not one of the three",
            "",
            "shape",
            json!("pure"),
        ),
        (
            "a connection that is neither",
            "",
            "connection",
            json!("always"),
        ),
        (
            "an effect that keeps a state",
            "",
            "state",
            json!({"type": "object"}),
        ),
        (
            "an effect that names a runner",
            "",
            "runner",
            json!("temporal"),
        ),
        (
            "an effect that leaves kinds to its nodes",
            "",
            "node_kinds",
            json!({"stated_by": "remedies"}),
        ),
        (
            "an effect that states another port",
            "/ports",
            "done",
            json!({"schema": {}}),
        ),
        (
            "an effect's port that closes",
            "/ports/main",
            "closes",
            json!(true),
        ),
        (
            "a config schema that is no object",
            "",
            "config",
            json!(true),
        ),
        (
            "an example with a field that an example does not take",
            "",
            "examples",
            json!([{"with": {}, "port": "main", "output": {}, "note": "x"}]),
        ),
        ("an attempt's time of 0", "", "timeout_seconds", json!(0)),
    ];

    assert_manifest_refuses(&effect(), &cases);
}

/// A manifest's schema refuses a kind and a version in each form that the manifest page does not give.
///
/// Scenario: a manifest of an effect that passes is given a kind or a version with one fault at a time.
///
/// Expected behavior:
/// - each of the planted manifests is refused, among them a name and a version one character past either end of their bounds.
#[test]
fn a_manifest_whose_kind_or_version_has_a_fault_is_refused() {
    let name = "a".repeat(129);
    let version = "1".repeat(65);
    let cases = [
        ("a version of 65 characters", "", "version", json!(version)),
        (
            "a kind that carries a version",
            "",
            "kind",
            json!("shop.refund@1"),
        ),
        (
            "a kind of 129 characters after its namespace",
            "",
            "kind",
            json!(format!("shop.{name}")),
        ),
        (
            "a kind of kinegraph's own of 129 characters",
            "",
            "kind",
            json!(name),
        ),
        ("an empty version", "", "version", json!("")),
        (
            "a namespace with no name after it",
            "",
            "kind",
            json!("shop."),
        ),
        ("an empty kind", "", "kind", json!("")),
    ];

    assert_manifest_refuses(&effect(), &cases);
}

/// A manifest's schema refuses each field and form of a process that the manifest page does not allow.
///
/// Scenario: a manifest of a process that passes is planted with one fault at a time.
///
/// Expected behavior:
/// - the manifest without a fault passes, and so does one of a mounted process;
/// - each of the planted manifests is refused.
#[test]
fn a_process_with_a_fault_is_refused() {
    let mounted = json!({
        "manifest": 1, "kind": "shop.pick", "version": "1", "shape": "process",
        "description": "Wait for a pick.", "config": {"type": "object"},
        "ports": {"picked": {"closes": true, "schema": {"type": "object"}}},
        "runner": "temporal", "timeout_seconds": 86_400
    });
    let cases = [
        (
            "a runner that is not Temporal",
            "",
            "runner",
            json!("local"),
        ),
        ("a port whose cap is 0", "/ports/picked", "cap", json!(0)),
        (
            "a field that a port does not take",
            "/ports/picked",
            "kind",
            json!("x"),
        ),
        (
            "a port named as no node's id is",
            "/ports",
            "picked up!",
            json!({"closes": true, "schema": {}}),
        ),
        (
            "an event, which a trigger takes",
            "",
            "event",
            json!({"type": "object"}),
        ),
        (
            "node ports with a field that they do not take",
            "",
            "node_ports",
            json!({"stated_by": "ports", "schema": {}, "note": "x"}),
        ),
        (
            "node kinds with a field that they do not take",
            "",
            "node_kinds",
            json!({"stated_by": "remedies", "schema": {}}),
        ),
        ("an attempt's time of 0", "", "timeout_seconds", json!(0)),
    ];

    assert_eq!(File::Manifest.complaints(&mounted), Ok(Vec::new()));
    assert_manifest_refuses(&process(), &cases);
}

/// A manifest's schema refuses what a trigger does not take.
///
/// Scenario: a manifest of a kind of event that passes is planted with one fault at a time.
///
/// Expected behavior:
/// - the manifest without a fault passes;
/// - each of the planted manifests is refused.
#[test]
fn a_trigger_with_a_fault_is_refused() {
    let cases = [
        (
            "a kind with no namespace",
            "",
            "kind",
            json!("ticket_opened"),
        ),
        (
            "a trigger that is tried again",
            "",
            "retry",
            json!({"attempts": 2}),
        ),
        (
            "a trigger that states a port",
            "",
            "ports",
            json!({"main": {"schema": {}}}),
        ),
        (
            "a trigger that leaves kinds to its nodes",
            "",
            "node_kinds",
            json!({"stated_by": "remedies"}),
        ),
        (
            "a kind of 129 characters after its namespace",
            "",
            "kind",
            json!(format!("tickets.{}", "a".repeat(129))),
        ),
        (
            "a namespace with no name after it",
            "",
            "kind",
            json!("tickets."),
        ),
    ];

    assert_manifest_refuses(&trigger(), &cases);
}

/// A manifest's schema refuses a failure whose error type or whose fields are not as the errors page gives them, and any failure of a trigger.
///
/// Scenario: an effect and a process that each state two failures of their own, one with the schema of its details, are planted with one fault at a time; a kind of event is given a failure.
///
/// Expected behavior:
/// - each manifest that states its failures passes;
/// - each of the planted manifests is refused, among them an error type of one part and a failure with no description;
/// - the trigger that states a failure is refused.
#[test]
fn a_manifest_whose_failures_have_a_fault_is_refused() {
    let failure = |error_type: &str| json!({error_type: {"description": "The desk is closed."}});
    let stated = json!({
        "shop.busy": {"description": "The desk is closed."},
        "shop.refused": {"description": "The desk refused.", "details": {"type": "object"}}
    });
    // One part alone, of each kind of character that a part takes, so that none of them joins
    // parts; then, where a part opens, where it goes on and where it ends, each kind of character
    // that a kind's name takes and the place does not; then a dot at the end.
    let forms = [
        "my_shop2a",
        "Shop.busy",
        "9shop.busy",
        "_shop.busy",
        "-shop.busy",
        ".shop.busy",
        "sHop.busy",
        "my-shop.busy",
        "shoP.busy",
        "shop-.busy",
        "shop.Busy",
        "shop.9busy",
        "shop._busy",
        "shop.-busy",
        "shop..busy",
        "shop.bUsy",
        "shop.too-busy",
        "shop.busY",
        "shop.busy-",
        "shop.busy.",
    ]
    .map(|form| (form, "", "failures", failure(form)));
    let cases = [
        ("no description", "", "failures", json!({"shop.busy": {}})),
        (
            "a field that a failure does not take",
            "/failures/shop.busy",
            "retryable",
            json!(true),
        ),
        (
            "details that are no schema",
            "/failures/shop.busy",
            "details",
            json!(true),
        ),
        ("failures as a list", "", "failures", json!(["shop.busy"])),
    ];

    for base in [effect(), process()] {
        let base = planted(base, "", "failures", stated.clone()).unwrap();
        assert_manifest_refuses(&base, &forms);
        assert_manifest_refuses(&base, &cases);
    }
    assert_manifest_refuses(
        &trigger(),
        &[("a trigger's failure", "", "failures", failure("shop.busy"))],
    );
}

/// A lock file's schema refuses another version, and a kind that is no manifest.
///
/// Scenario: a lock file of one manifest that passes is planted with one fault at a time.
///
/// Expected behavior:
/// - the lock file without a fault passes;
/// - each of the planted lock files is refused.
#[test]
fn a_lock_file_with_a_fault_is_refused() {
    let base = json!({"lock": 1, "kinds": [effect()]});
    let cases = [
        ("another version of the format", "", "lock", json!(2)),
        (
            "a kind that is no manifest",
            "",
            "kinds",
            json!([{"kind": "shop.refund"}]),
        ),
        (
            "a field that the lock file does not take",
            "",
            "digest",
            json!("x"),
        ),
    ];

    assert_eq!(File::Lock.complaints(&base).unwrap(), Vec::<String>::new());
    assert_eq!(
        passed(File::Lock, &base, &cases).unwrap(),
        Vec::<String>::new()
    );
}
