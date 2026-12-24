// SPDX-License-Identifier: Apache-2.0
//! What the worker's calls write, against worker §2 and §3 and errors §1, and what an error's details write where a type states them, against errors §3.1.

use access::Space;
use kinegraph_runs::{ConnectionNotFound, Found, Pointer, SecretNotFound, SecretWhat, Violation};
use serde_json::{Value, json};

use crate::literals::written;
use crate::worker::values::{self, JOB};

/// A `take` writes the protocol's version and what the worker says, and leaves out a wait that it does not give.
///
/// Scenario: a `take` that waits for no job, and one with two kinds and a wait of 60 seconds, are written as JSON.
///
/// Expected behavior:
/// - the first is the protocol `1`, the name, the build, the one kind and `max_jobs`, and no `wait_seconds`;
/// - the second holds both kinds in their order, and `wait_seconds` 60.
#[test]
fn a_take_writes_what_the_worker_says() {
    assert_eq!(
        written(&values::bare_take()),
        json!({"protocol": 1, "name": "refunds-1", "build": "4fc4313", "kinds": ["shop.refund@1"], "max_jobs": 1})
    );
    assert_eq!(
        written(&values::take()),
        json!({
            "protocol": 1,
            "name": "refunds-1",
            "build": "4fc4313",
            "kinds": ["shop.refund@1", "shop.refund@2"],
            "max_jobs": 100,
            "wait_seconds": 60,
        })
    );
}

/// An attempt at an effect's work is written with its configuration under `given`, and its key and tag as their texts.
///
/// Scenario: what `take` answers with two attempts, one that names no connection and reads no secret, and one with a connection and a secret read, is written as JSON.
///
/// Expected behavior:
/// - the key and the tag are the texts that they were given, and the configuration is under `given.config`, with null where the secret goes;
/// - the bare attempt holds no `connection`, and an empty list of secrets; the other holds both.
#[test]
fn an_attempt_at_an_effect_carries_its_configuration_and_its_texts() {
    let space: Space = "team-a".parse().unwrap();

    let reply = written(&values::take_reply(&space));

    let bare = json!({
        "key": JOB,
        "attempt": 1,
        "kind": "shop.refund",
        "version": "1",
        "run": "run-1",
        "node": "refund",
        "tag": "[]",
        "space": "team-a",
        "given": {"config": {"order": "A-1", "amount": 12.5, "key": null}},
        "secrets": [],
        "deadline": "2026-12-20T23:00:30Z",
        "trace": "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01",
    });
    let mut full = bare.clone();
    full["connection"] = json!("shop-eu");
    full["secrets"] = json!([{"name": "shop_key", "at": "/key"}]);
    assert_eq!(reply, json!({"jobs": [bare, full]}));
}

/// A `beat` names its attempt, and what it answers is one verdict.
///
/// Scenario: a `beat` for the first attempt, and the reply with each verdict, are written as JSON.
///
/// Expected behavior:
/// - the `beat` is the protocol `1`, the key and the attempt's number;
/// - the replies are `go_on`, `stop` and `unknown`, each under `verdict`.
#[test]
fn a_beat_names_its_attempt_and_is_answered_with_a_verdict() {
    assert_eq!(
        written(&values::beat()),
        json!({"protocol": 1, "key": JOB, "attempt": 1})
    );
    assert_eq!(
        values::beat_replies().map(|reply| written(&reply)),
        [
            json!({"verdict": "go_on"}),
            json!({"verdict": "stop"}),
            json!({"verdict": "unknown"})
        ]
    );
}

/// A `settle` holds exactly one of a result and a failure, and a failure is an error with `retryable`, and `retry_after_seconds` where it says how long to wait.
///
/// Scenario: a `settle` of the first attempt with a result, with a failure that leaves out what it may, and with one that gives every field, is written as JSON.
///
/// Expected behavior:
/// - the first holds `result`, the payload, and no `failure`;
/// - the second holds a `failure` of `type`, `message` and `retryable` alone;
/// - the third's failure holds `details` and `retry_after_seconds` too.
#[test]
fn a_settle_holds_a_result_or_a_failure() {
    let [result, bare, full] = values::settles().map(|settle| written(&settle));

    assert_eq!(
        result,
        json!({"protocol": 1, "key": JOB, "attempt": 1, "result": {"refund": "R-9"}})
    );
    assert_eq!(
        bare,
        json!({
            "protocol": 1,
            "key": JOB,
            "attempt": 1,
            "failure": {"type": "attempt.crashed", "message": "the kind's code ended in an error", "retryable": true},
        })
    );
    assert_eq!(
        full["failure"],
        json!({
            "type": "shop.busy",
            "message": "the shop asked to wait",
            "details": {"queue": 3},
            "retryable": true,
            "retry_after_seconds": 1.5,
        })
    );
}

/// What `settle` answers is one verdict, and the violation beside `violated` alone.
///
/// Scenario: the reply with each verdict is written as JSON.
///
/// Expected behavior:
/// - `accepted`, `ended` and `unknown` are their verdict alone;
/// - `violated` holds the violation's `at`, `expected` and `found`, and nothing of the value.
#[test]
fn a_settle_is_answered_with_a_verdict_and_a_violation_beside_violated() {
    assert_eq!(
        values::settle_replies().map(|reply| written(&reply)),
        [
            json!({"verdict": "accepted"}),
            json!({"verdict": "ended"}),
            json!({"verdict": "unknown"}),
            json!({"verdict": "violated", "violation": {"at": "/refund", "expected": "text", "found": "number"}}),
        ]
    );
}

/// An error's details that a type states are the object that the type writes, and are read back as the type (errors §3.1).
///
/// Scenario: the details of `secret.not_found` with each of its four words, and a violation as the details of `given.violated`, under `config` and at a key with `/` in it, are each given as an error's details, written by serde, and read back; the details of `connection.not_found` are written by serde and read back.
///
/// Expected behavior:
/// - a secret's details are `name` and `what`, the word being `folder`, `space`, `file` or `text`, which `Display` writes too;
/// - a violation's details are `at`, the pointer as text, `expected`, and `found`, its word;
/// - each of the two is the object that serde writes of its type, and is read back as the value that it was written from;
/// - a connection's details are written as `name` alone, and read back;
/// - a secret's details whose word is none of the four are not read.
#[test]
fn the_details_that_a_type_states_are_the_object_that_it_writes() {
    for (what, word) in [
        (SecretWhat::Folder, "folder"),
        (SecretWhat::Space, "space"),
        (SecretWhat::File, "file"),
        (SecretWhat::Text, "text"),
    ] {
        let secret = SecretNotFound {
            name: "shop_key".to_owned(),
            what,
        };
        let details = Value::Object(secret.details());
        assert_eq!(details, json!({"name": "shop_key", "what": word}));
        assert_eq!(serde_json::to_value(&secret).unwrap(), details);
        assert_eq!(
            serde_json::from_value::<SecretNotFound>(details).unwrap(),
            secret
        );
        assert_eq!(what.to_string(), word);
    }
    let connection = ConnectionNotFound {
        name: "crm".to_owned(),
    };
    let details = serde_json::to_value(&connection).unwrap();
    assert_eq!(details, json!({"name": "crm"}));
    assert_eq!(
        serde_json::from_value::<ConnectionNotFound>(details).unwrap(),
        connection
    );
    let violation = Violation {
        at: Pointer::root().key("config").key("retry").key("a/b"),
        expected: "an integer".to_owned(),
        found: Found::Missing,
    };
    let details = Value::Object(violation.details());
    assert_eq!(
        details,
        json!({"at": "/config/retry/a~1b", "expected": "an integer", "found": "missing"})
    );
    assert_eq!(serde_json::to_value(&violation).unwrap(), details);
    assert_eq!(
        serde_json::from_value::<Violation>(details).unwrap(),
        violation
    );
    let unknown = json!({"name": "shop_key", "what": "vault"});
    assert!(serde_json::from_value::<SecretNotFound>(unknown).is_err());
}
