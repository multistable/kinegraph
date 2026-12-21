// SPDX-License-Identifier: Apache-2.0
//! The worker's calls, against the schema that the crate writes for them. The values are the runs crate's, whose own test holds the exact JSON that they write.

use access::Space;
use serde_json::{Value, json};

use crate::schemas::{complaints_at, complaints_of_at};
use crate::worker_values::{self as calls, written};

/// Where the crate writes the schema of the worker's calls.
const SCHEMA: &str = "contracts/schemas/worker.v1.json";

/// Returns the complaints of one definition of the schema, read alone, about a value, or why the schema cannot be read.
fn complaints(definition: &str, value: &Value) -> Result<Vec<String>, String> {
    complaints_of_at(SCHEMA, definition, value)
}

/// Returns each body and each answer that the types write, with their attempts in a space, by the definition that states it.
fn every_value(space: &Space) -> Vec<(&'static str, Value)> {
    let mut values = vec![
        ("Take", written(&calls::bare_take())),
        ("Take", written(&calls::take())),
        ("TakeReply", written(&calls::take_reply(space))),
        ("TakeReply", json!({"jobs": []})),
        ("Beat", written(&calls::beat())),
    ];
    values.extend(calls::beat_replies().map(|reply| ("BeatReply", written(&reply))));
    values.extend(calls::settles().map(|settle| ("Settle", written(&settle))));
    values.extend(calls::settle_replies().map(|reply| ("SettleReply", written(&reply))));
    values
}

/// What the types write passes the definition of its own, and the schema's root.
///
/// Scenario: a `take` bare and with every field given, what `take` answers with two attempts and with none, a `beat`, what `beat` answers with each verdict, a `settle` with a result, a bare failure and a full one, and what `settle` answers with each verdict, are written as JSON and validated against their definitions in `contracts/schemas/worker.v1.json`, each read alone, and against the schema's root.
///
/// Expected behavior:
/// - each passes its definition;
/// - each passes the root.
#[test]
fn what_the_types_write_passes_its_definition() {
    let space: Space = "team-a".parse().unwrap();

    for (definition, value) in every_value(&space) {
        assert_eq!(complaints(definition, &value), Ok(Vec::new()), "{value}");
        assert_eq!(complaints_at(SCHEMA, &value), Ok(Vec::new()), "{value}");
    }
}

/// A body holds no member that its call does not take, and a failure and a violation are exact, while an answer is read past a member more.
///
/// Scenario: one member more is planted on each body, on a settlement's failure, on a violation and on each answer, and on an attempt and a secret read in what `take` answers.
///
/// Expected behavior:
/// - each body, the failure and the violation have a complaint;
/// - each answer, the attempt and the secret read pass.
#[test]
fn a_body_takes_no_member_more_and_an_answer_is_read_past_one() {
    let space: Space = "team-a".parse().unwrap();
    let [_, _, settle] = calls::settles().map(|settle| written(&settle));
    let violated = written(&calls::settle_replies()[3]);
    let refused = [
        ("Take", written(&calls::take()), ""),
        ("Beat", written(&calls::beat()), ""),
        ("Settle", settle.clone(), ""),
        ("Settle", settle, "/failure"),
        ("SettleReply", violated.clone(), "/violation"),
    ];
    let read_past = [
        ("TakeReply", written(&calls::take_reply(&space)), ""),
        ("TakeReply", written(&calls::take_reply(&space)), "/jobs/1"),
        (
            "TakeReply",
            written(&calls::take_reply(&space)),
            "/jobs/1/secrets/0",
        ),
        ("BeatReply", written(&calls::beat_replies()[0]), ""),
        ("SettleReply", violated, ""),
    ];

    for (definition, value, at) in refused {
        let mut more = value;
        more.pointer_mut(at).unwrap()["note"] = json!("one more");
        assert_ne!(complaints(definition, &more), Ok(Vec::new()), "{more}");
    }
    for (definition, value, at) in read_past {
        let mut more = value;
        more.pointer_mut(at).unwrap()["note"] = json!("read past");
        assert_eq!(complaints(definition, &more), Ok(Vec::new()), "{more}");
    }
}

/// The schema refuses what the pages do not admit in a body or an answer.
///
/// Scenario: what the types write is planted with one fault at a time: a `take` with no kind, a kind with no version, 0 and 101 jobs, a wait of 61 seconds and the protocol 2; an attempt numbered 0, in a space in upper case, with an empty connection and a secret named in upper case; a `beat` with no key; a `settle` with both a result and a failure, and with neither; a failure whose error type has one part, that waits -1 seconds, or has no `retryable`; a `beat` answered `go`; and `settle` answered `accepted` beside a violation, `violated` with none, and a violation with no `found`.
///
/// Expected behavior:
/// - each has a complaint.
#[test]
fn a_planted_body_or_answer_is_refused() {
    let space: Space = "team-a".parse().unwrap();
    let take = written(&calls::take());
    let reply = written(&calls::take_reply(&space));
    let [result, _, failure] = calls::settles().map(|settle| written(&settle));
    let [accepted, _, _, violated] = calls::settle_replies().map(|reply| written(&reply));
    let (both, beside) = (failure["failure"].clone(), violated["violation"].clone());
    let go = json!({"verdict": "go"});
    let planted = [
        ("Take", &take, "/kinds", Some(json!([]))),
        ("Take", &take, "/kinds/0", Some(json!("shop.refund"))),
        ("Take", &take, "/max_jobs", Some(json!(0))),
        ("Take", &take, "/max_jobs", Some(json!(101))),
        ("Take", &take, "/wait_seconds", Some(json!(61))),
        ("Take", &take, "/protocol", Some(json!(2))),
        ("TakeReply", &reply, "/jobs/0/attempt", Some(json!(0))),
        ("TakeReply", &reply, "/jobs/0/space", Some(json!("Team-A"))),
        ("TakeReply", &reply, "/jobs/1/connection", Some(json!(""))),
        (
            "TakeReply",
            &reply,
            "/jobs/1/secrets/0/name",
            Some(json!("A")),
        ),
        ("Beat", &written(&calls::beat()), "/key", None),
        ("Settle", &result, "/failure", Some(both)),
        ("Settle", &result, "/result", None),
        ("Settle", &failure, "/failure/type", Some(json!("crashed"))),
        (
            "Settle",
            &failure,
            "/failure/retry_after_seconds",
            Some(json!(-1)),
        ),
        ("Settle", &failure, "/failure/retryable", None),
        ("BeatReply", &go, "", None),
        ("SettleReply", &accepted, "/violation", Some(beside)),
        ("SettleReply", &violated, "/violation", None),
        ("SettleReply", &violated, "/violation/found", None),
    ];
    for (definition, value, pointer, fault) in planted {
        let mut planted = value.clone();
        plant(&mut planted, pointer, fault);
        let found = complaints(definition, &planted);
        assert_ne!(found, Ok(Vec::new()), "{planted}");
    }
}

/// Puts a fault at a JSON Pointer, in place of what stands there or as a member more of the object above it, or takes out what stands there where there is no fault. The pointer `""` with no fault leaves the value as it is.
fn plant(value: &mut Value, pointer: &str, fault: Option<Value>) {
    if let (Some(there), Some(fault)) = (value.pointer_mut(pointer), fault.as_ref()) {
        *there = fault.clone();
        return;
    }
    let Some((above, key)) = pointer.rsplit_once('/') else {
        return;
    };
    if let Some(Value::Object(object)) = value.pointer_mut(above) {
        match fault {
            Some(fault) => object.insert(key.to_owned(), fault),
            None => object.remove(key),
        };
    }
}
