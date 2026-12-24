// SPDX-License-Identifier: Apache-2.0
//! The bodies of `start` and `read` as the calls read them (API §1, §4; types §2.5): every body that the formats' readers refuse is refused first, `malformed` at its place, by the call's published schema in the validator's words, or, of a label's text past a value's bound, by the run's labels' own judgment; every body at a bound is read; and a label named twice is refused by access's door before the call reads it.

use kinegraph_runs::{Read, Start};
use machine::violated;
use output::{read_schema, start_schema};
use serde_json::{Value, json};
use validator::Validator;

use crate::{Server, sent};

/// One of the two calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Of {
    /// `start`.
    Start,
    /// `read`.
    Read,
}

/// Returns whether the formats' reader of the body of `call` reads `body`.
fn is_read(call: Of, body: &Value) -> bool {
    match call {
        Of::Start => serde_json::from_value::<Start>(body.clone()).is_ok(),
        Of::Read => serde_json::from_value::<Read>(body.clone()).is_ok(),
    }
}

/// Returns what the validator says that the definition of the body of `call` in its published schema expected of `body`, where it refuses it.
fn expected_by_the_schema(call: Of, body: &Value) -> Option<String> {
    let (schema, definition) = match call {
        Of::Start => (start_schema(), "/$defs/Start"),
        Of::Read => (read_schema(), "/$defs/Read"),
    };
    let validator = Validator::new(&schema)
        .unwrap()
        .at(&definition.parse().unwrap())
        .unwrap();
    violated(&validator, body).map(|violation| violation.expected)
}

/// Returns the reply to `body` of `call` by a server whose space `shop` has `orders` live, the call answered at once.
fn replied(call: Of, body: &Value) -> crate::Replied {
    let server = Server::shop(1);
    match call {
        Of::Start => server.start(body),
        Of::Read => server.read(body),
    }
}

/// Returns a label's text that JSON writes, with its quotes, in `bytes` bytes, of `a`s where `escaped` is false, and else of quotes, each written as two bytes, and one `a` where `bytes` is odd.
fn text_of(bytes: usize, escaped: bool) -> String {
    let inside = bytes - 2;
    if escaped {
        format!("{}{}", "\"".repeat(inside / 2), "a".repeat(inside % 2))
    } else {
        "a".repeat(inside)
    }
}

/// What a label's text past a value's bound is said to have expected.
const WITHIN_THE_BOUND: &str = "text of at most 1048576 bytes, written as JSON with its quotes";

/// Every body that the formats' reader of `start` or of `read` refuses is refused first, `malformed` at its place with what was found there: by its call's published schema, in the validator's words, and, of a label's text past a value's bound, by the run's labels' own judgment, in the words of a text's length.
///
/// Scenario: for each refusal of the two readers, a body that holds it: no `workflow`, or one that is null, a number or no workflow's name; a member that the call does not take; an `event`, a `key`, `labels` or a `trigger` that is null or of another form; a key that is empty; a label's name that is not a label's, its text that is no text, and its text one byte past 1,048,576 written as JSON, of letters and of escaped quotes; no `run`, or one that is null or a number; an `after` that is null, 0, below 0, with a fraction, a text, or past 2^64 − 1, written whole and as `1e20`; a `wait_seconds` that is null, past 60, below 0, with a fraction, or a text; and a `wait_seconds` with no `after`. Each is replied to by a server.
///
/// Expected behavior:
/// - the reader refuses each;
/// - each is `malformed`, with status 400, at the place and with the kind found that the list says;
/// - its `expected` is the validator's of the call's schema, and, of a label's text past the bound, the words of the bound, which the schema does not refuse.
#[test]
fn every_body_that_a_reader_refuses_is_malformed_at_its_place() {
    let past =
        |escaped| json!({"workflow": "orders", "labels": {"team": text_of(1_048_577, escaped)}});
    let rows = [
        (Of::Start, json!({}), "/workflow", "missing"),
        (Of::Start, json!({"workflow": null}), "/workflow", "null"),
        (Of::Start, json!({"workflow": 1}), "/workflow", "number"),
        (
            Of::Start,
            json!({"workflow": "Orders"}),
            "/workflow",
            "string",
        ),
        (
            Of::Start,
            json!({"workflow": "orders", "x": 1}),
            "/x",
            "number",
        ),
        (
            Of::Start,
            json!({"workflow": "orders", "event": null}),
            "/event",
            "null",
        ),
        (
            Of::Start,
            json!({"workflow": "orders", "event": []}),
            "/event",
            "array",
        ),
        (
            Of::Start,
            json!({"workflow": "orders", "key": null}),
            "/key",
            "null",
        ),
        (
            Of::Start,
            json!({"workflow": "orders", "key": ""}),
            "/key",
            "string",
        ),
        (
            Of::Start,
            json!({"workflow": "orders", "key": 1}),
            "/key",
            "number",
        ),
        (
            Of::Start,
            json!({"workflow": "orders", "labels": null}),
            "/labels",
            "null",
        ),
        (
            Of::Start,
            json!({"workflow": "orders", "labels": []}),
            "/labels",
            "array",
        ),
        (
            Of::Start,
            json!({"workflow": "orders", "labels": {"Team": "a"}}),
            "/labels",
            "object",
        ),
        (
            Of::Start,
            json!({"workflow": "orders", "labels": {"team": 1}}),
            "/labels/team",
            "number",
        ),
        (Of::Start, past(false), "/labels/team", "string"),
        (Of::Start, past(true), "/labels/team", "string"),
        (
            Of::Start,
            json!({"workflow": "orders", "trigger": null}),
            "/trigger",
            "null",
        ),
        (
            Of::Start,
            json!({"workflow": "orders", "trigger": 1}),
            "/trigger",
            "number",
        ),
        (
            Of::Start,
            json!({"workflow": "orders", "trigger": "a.b"}),
            "/trigger",
            "string",
        ),
        (Of::Read, json!({}), "/run", "missing"),
        (Of::Read, json!({"run": null}), "/run", "null"),
        (Of::Read, json!({"run": 1}), "/run", "number"),
        (Of::Read, json!({"run": "r", "x": 1}), "/x", "number"),
        (
            Of::Read,
            json!({"run": "r", "after": null}),
            "/after",
            "null",
        ),
        (
            Of::Read,
            json!({"run": "r", "after": 0}),
            "/after",
            "number",
        ),
        (
            Of::Read,
            json!({"run": "r", "after": -1}),
            "/after",
            "number",
        ),
        (
            Of::Read,
            json!({"run": "r", "after": 1.5}),
            "/after",
            "number",
        ),
        (
            Of::Read,
            json!({"run": "r", "after": "1"}),
            "/after",
            "string",
        ),
        (
            Of::Read,
            serde_json::from_str(r#"{"run": "r", "after": 18446744073709551616}"#).unwrap(),
            "/after",
            "number",
        ),
        (
            Of::Read,
            json!({"run": "r", "after": 1e20}),
            "/after",
            "number",
        ),
        (
            Of::Read,
            json!({"run": "r", "after": 1, "wait_seconds": null}),
            "/wait_seconds",
            "null",
        ),
        (
            Of::Read,
            json!({"run": "r", "after": 1, "wait_seconds": 61}),
            "/wait_seconds",
            "number",
        ),
        (
            Of::Read,
            json!({"run": "r", "after": 1, "wait_seconds": -1}),
            "/wait_seconds",
            "number",
        ),
        (
            Of::Read,
            json!({"run": "r", "after": 1, "wait_seconds": 1.5}),
            "/wait_seconds",
            "number",
        ),
        (
            Of::Read,
            json!({"run": "r", "after": 1, "wait_seconds": "1"}),
            "/wait_seconds",
            "string",
        ),
        (
            Of::Read,
            json!({"run": "r", "wait_seconds": 1}),
            "/after",
            "missing",
        ),
    ];
    for (call, body, at, found) in rows {
        let reply = replied(call, &body);
        let (reason, details) = reply.problem();
        let expected = expected_by_the_schema(call, &body);
        let shown = format!("{call:?} {at} {found}");

        assert!(!is_read(call, &body), "{shown}");
        assert_eq!(
            (reply.status, reason.as_str()),
            (400, "malformed"),
            "{shown}"
        );
        assert_eq!(
            (&details["at"], &details["found"]),
            (&json!(at), &json!(found)),
            "{shown}"
        );
        let words = expected.unwrap_or_else(|| WITHIN_THE_BOUND.to_owned());
        assert_eq!(details["expected"], json!(words), "{shown}");
        assert_eq!(details.as_object().unwrap().len(), 3, "{shown}");
    }
}

/// Every body at a bound is read, and the call goes on to its use case: an `after` of 2^64 − 1, which the schema passes, and a label's text of 1,048,576 bytes written as JSON, of letters and of escaped quotes, which the run's labels take.
///
/// Scenario: a server whose space `shop` has `orders` live is asked `read` of a run that was never started after 18446744073709551615, and `start` of `orders` with a label whose text JSON writes in 1,048,576 bytes, of letters and of escaped quotes.
///
/// Expected behavior:
/// - the reader reads each, and the schema passes each;
/// - the `read` is `not_found`, since its run is not in the space; and each `start` is `started`.
#[test]
fn a_body_at_each_bound_is_read() {
    let after: Value =
        serde_json::from_str(r#"{"run": "never-started", "after": 18446744073709551615}"#).unwrap();
    assert!(is_read(Of::Read, &after));
    assert_eq!(expected_by_the_schema(Of::Read, &after), None);
    assert_eq!(replied(Of::Read, &after).problem().0, "not_found");

    for escaped in [false, true] {
        let body = json!({"workflow": "orders", "labels": {"team": text_of(1_048_576, escaped)}});
        assert!(is_read(Of::Start, &body), "{escaped}");
        assert_eq!(expected_by_the_schema(Of::Start, &body), None, "{escaped}");
        let reply = replied(Of::Start, &body);
        assert_eq!(reply.status, 200, "{escaped}");
        assert_eq!(reply.json()["verdict"], "started", "{escaped}");
    }
}

/// Of a body whose labels hold two texts past the bound, the label refused is the first in the order of the names, byte by byte, whatever the order in which the body writes them.
///
/// Scenario: `start` of `orders` with the labels `b` and `a`, written in that order, each with a text one byte past the bound.
///
/// Expected behavior:
/// - it is `malformed` at `/labels/a`.
#[test]
fn of_two_texts_past_the_bound_the_first_name_is_refused() {
    let past = text_of(1_048_577, false);
    let body: Value = serde_json::from_str(&format!(
        r#"{{"workflow": "orders", "labels": {{"b": "{past}", "a": "{past}"}}}}"#
    ))
    .unwrap();
    let written: Vec<&String> = body["labels"].as_object().unwrap().keys().collect();
    assert_eq!(written, ["b", "a"]);

    let (reason, details) = replied(Of::Start, &body).problem();
    assert_eq!(reason, "malformed");
    assert_eq!(details["at"], "/labels/a");
}

/// A label named twice in a body is refused by access's door, as every key named twice is, before the call reads the body: a client is told where its second naming stands.
///
/// Scenario: a client sends `start` of `orders` in `shop` with the labels `team`, then `team` again with a number.
///
/// Expected behavior:
/// - it is `malformed`, with status 400, at `/labels/team`, expecting a key that its object names once and finding a number.
#[test]
fn a_label_named_twice_is_malformed_at_its_second_naming() {
    let server = Server::shop(1);
    let reply = sent(
        &server,
        "/v1/spaces/shop/runs/start",
        r#"{"workflow": "orders", "labels": {"team": "a", "team": 1}}"#,
    );

    assert_eq!(reply.status, 400);
    assert_eq!(
        reply.problem(),
        (
            "malformed".to_owned(),
            json!({"at": "/labels/team", "expected": "a key that its object names once", "found": "number"})
        )
    );
}
