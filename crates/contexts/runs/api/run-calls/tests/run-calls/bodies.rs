// SPDX-License-Identifier: Apache-2.0
//! The bodies of `start`, `read` and `message` as the calls read them (API §1, §4; types §2.5): every body that the formats' readers refuse is refused first, `malformed` at its place, by the call's published schema in the validator's words, or, of a label's text past a value's bound, by the run's labels' own judgment; every body at a bound is read, and the two bounds of a message are in `messages.rs`; and a label named twice is refused by access's judge before the call reads it (API §3, step 5).

use kinegraph_runs::{MessageBody, Read, Start};
use output::{message_schema, read_schema, start_schema};
use serde_json::{Value, json};

use crate::replied::first_unmet;
use crate::{Server, sent};

/// One of the three calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Of {
    /// `start`.
    Start,
    /// `read`.
    Read,
    /// `message`.
    Message,
}

/// Returns whether the formats' reader of the body of `call` reads `body`.
fn is_read(call: Of, body: &Value) -> bool {
    match call {
        Of::Start => serde_json::from_value::<Start>(body.clone()).is_ok(),
        Of::Read => serde_json::from_value::<Read>(body.clone()).is_ok(),
        Of::Message => serde_json::from_value::<MessageBody>(body.clone()).is_ok(),
    }
}

/// Returns what the validator says that the definition of the body of `call` in its published schema expected of `body`, where it refuses it.
fn expected_by_the_schema(call: Of, body: &Value) -> Option<String> {
    let (schema, definition) = match call {
        Of::Start => (start_schema(), "/$defs/Start"),
        Of::Read => (read_schema(), "/$defs/Read"),
        Of::Message => (message_schema(), "/$defs/MessageBody"),
    };
    first_unmet(&schema, definition, body).map(|(_, expected, _)| expected)
}

/// Returns the reply to `body` of `call` by a server whose space `shop` has `orders` live, the call answered at once.
fn replied(call: Of, body: &Value) -> crate::Replied {
    let server = Server::shop(1);
    match call {
        Of::Start => server.start(body),
        Of::Read => server.read(body),
        Of::Message => server.message(body),
    }
}

/// How a label's text is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Written {
    /// Of letters, each written as one byte.
    Letters,
    /// Of quotes, each escaped and written as two bytes, and one letter where the count is odd.
    Quotes,
}

/// Returns a label's text that JSON writes, with its quotes, in `bytes` bytes, as `written`.
fn text_of(bytes: usize, written: Written) -> String {
    let inside = bytes - 2;
    match written {
        Written::Letters => "a".repeat(inside),
        Written::Quotes => format!("{}{}", "\"".repeat(inside / 2), "a".repeat(inside % 2)),
    }
}

/// What a label's text past a value's bound is said to have expected.
const WITHIN_THE_BOUND: &str =
    "text with no U+0000, of at most 1048576 bytes written as JSON with its quotes";

/// Each body that a reader refuses and the schema states, as JSON text: its call, the body, and where it is refused with the kind found there.
const REFUSED: &[(Of, &str, &str, &str)] = &[
    (Of::Start, "{}", "/workflow", "missing"),
    (Of::Start, r#"{"workflow": null}"#, "/workflow", "null"),
    (Of::Start, r#"{"workflow": 1}"#, "/workflow", "number"),
    (
        Of::Start,
        r#"{"workflow": "Orders"}"#,
        "/workflow",
        "string",
    ),
    (
        Of::Start,
        r#"{"workflow": "orders", "x": 1}"#,
        "/x",
        "number",
    ),
    (
        Of::Start,
        r#"{"workflow": "orders", "event": null}"#,
        "/event",
        "null",
    ),
    (
        Of::Start,
        r#"{"workflow": "orders", "event": []}"#,
        "/event",
        "array",
    ),
    (
        Of::Start,
        r#"{"workflow": "orders", "key": null}"#,
        "/key",
        "null",
    ),
    (
        Of::Start,
        r#"{"workflow": "orders", "key": ""}"#,
        "/key",
        "string",
    ),
    (
        Of::Start,
        r#"{"workflow": "orders", "key": 1}"#,
        "/key",
        "number",
    ),
    (
        Of::Start,
        r#"{"workflow": "orders", "labels": null}"#,
        "/labels",
        "null",
    ),
    (
        Of::Start,
        r#"{"workflow": "orders", "labels": []}"#,
        "/labels",
        "array",
    ),
    (
        Of::Start,
        r#"{"workflow": "orders", "labels": {"Team": "a"}}"#,
        "/labels",
        "object",
    ),
    (
        Of::Start,
        r#"{"workflow": "orders", "labels": {"team": 1}}"#,
        "/labels/team",
        "number",
    ),
    (
        Of::Start,
        r#"{"workflow": "orders", "labels": {"team": "\u0000a"}}"#,
        "/labels/team",
        "string",
    ),
    (
        Of::Start,
        r#"{"workflow": "orders", "labels": {"team": "a\u0000b"}}"#,
        "/labels/team",
        "string",
    ),
    (
        Of::Start,
        r#"{"workflow": "orders", "labels": {"team": "a\u0000"}}"#,
        "/labels/team",
        "string",
    ),
    (
        Of::Start,
        r#"{"workflow": "orders", "trigger": null}"#,
        "/trigger",
        "null",
    ),
    (
        Of::Start,
        r#"{"workflow": "orders", "trigger": 1}"#,
        "/trigger",
        "number",
    ),
    (
        Of::Start,
        r#"{"workflow": "orders", "trigger": "a.b"}"#,
        "/trigger",
        "string",
    ),
    (Of::Read, "{}", "/run", "missing"),
    (Of::Read, r#"{"run": null}"#, "/run", "null"),
    (Of::Read, r#"{"run": 1}"#, "/run", "number"),
    (Of::Read, r#"{"run": "r", "x": 1}"#, "/x", "number"),
    (Of::Read, r#"{"run": "r", "after": null}"#, "/after", "null"),
    (Of::Read, r#"{"run": "r", "after": 0}"#, "/after", "number"),
    (Of::Read, r#"{"run": "r", "after": -1}"#, "/after", "number"),
    (
        Of::Read,
        r#"{"run": "r", "after": 1.5}"#,
        "/after",
        "number",
    ),
    (
        Of::Read,
        r#"{"run": "r", "after": "1"}"#,
        "/after",
        "string",
    ),
    (
        Of::Read,
        r#"{"run": "r", "after": 18446744073709551616}"#,
        "/after",
        "number",
    ),
    (
        Of::Read,
        r#"{"run": "r", "after": 1e20}"#,
        "/after",
        "number",
    ),
    (
        Of::Read,
        r#"{"run": "r", "after": 9007199254740992}"#,
        "/after",
        "number",
    ),
    (
        Of::Read,
        r#"{"run": "r", "after": 1, "wait_seconds": null}"#,
        "/wait_seconds",
        "null",
    ),
    (
        Of::Read,
        r#"{"run": "r", "after": 1, "wait_seconds": 61}"#,
        "/wait_seconds",
        "number",
    ),
    (
        Of::Read,
        r#"{"run": "r", "after": 1, "wait_seconds": -1}"#,
        "/wait_seconds",
        "number",
    ),
    (
        Of::Read,
        r#"{"run": "r", "after": 1, "wait_seconds": 1.5}"#,
        "/wait_seconds",
        "number",
    ),
    (
        Of::Read,
        r#"{"run": "r", "after": 1, "wait_seconds": "1"}"#,
        "/wait_seconds",
        "string",
    ),
    (
        Of::Read,
        r#"{"run": "r", "wait_seconds": 1}"#,
        "/after",
        "missing",
    ),
    (
        Of::Message,
        r#"{"id": "m", "receive": "paid", "payload": 1}"#,
        "/run",
        "missing",
    ),
    (
        Of::Message,
        r#"{"run": "r", "receive": "paid", "payload": 1}"#,
        "/id",
        "missing",
    ),
    (
        Of::Message,
        r#"{"run": "r", "id": "m", "payload": 1}"#,
        "/receive",
        "missing",
    ),
    (
        Of::Message,
        r#"{"run": "r", "id": "m", "receive": "paid"}"#,
        "/payload",
        "missing",
    ),
    (
        Of::Message,
        r#"{"run": 1, "id": "m", "receive": "paid", "payload": 1}"#,
        "/run",
        "number",
    ),
    (
        Of::Message,
        r#"{"run": "r", "id": null, "receive": "paid", "payload": 1}"#,
        "/id",
        "null",
    ),
    (
        Of::Message,
        r#"{"run": "r", "id": "", "receive": "paid", "payload": 1}"#,
        "/id",
        "string",
    ),
    (
        Of::Message,
        r#"{"run": "r", "id": "m", "receive": null, "payload": 1}"#,
        "/receive",
        "null",
    ),
    (
        Of::Message,
        r#"{"run": "r", "id": "m", "receive": "a.b", "payload": 1}"#,
        "/receive",
        "string",
    ),
    (
        Of::Message,
        r#"{"run": "r", "id": "m", "receive": "paid", "payload": 1, "sender": "ana"}"#,
        "/sender",
        "string",
    ),
    (
        Of::Message,
        r#"{"run": "r", "id": "m", "receive": "paid", "payload": 1, "node": "chat"}"#,
        "/node",
        "string",
    ),
    (
        Of::Message,
        r#"{"run": "r", "id": "m", "receive": "paid", "payload": 1, "tag": "[]"}"#,
        "/tag",
        "string",
    ),
    (
        Of::Message,
        r#"{"run": "r", "id": "m", "receive": "paid", "payload": 1, "name": "said"}"#,
        "/name",
        "string",
    ),
    (
        Of::Message,
        r#"{"run": "r", "id": "m", "node": "chat", "tag": "[]", "name": "said", "payload": 1}"#,
        "/name",
        "string",
    ),
];

/// Holds that `body` of `call` is replied to as `malformed` at `at`, finding `found`, with what `expected` says, or the words of a label's text where it says nothing.
fn malformed_at(call: Of, body: &Value, at: &str, found: &str) {
    let reply = replied(call, body);
    let (reason, details) = reply.problem();
    let words = expected_by_the_schema(call, body).unwrap_or_else(|| WITHIN_THE_BOUND.to_owned());
    let shown = format!("{call:?} {at} {found}");

    assert_eq!(
        (reply.status, reason.as_str()),
        (400, "malformed"),
        "{shown}"
    );
    assert_eq!(
        details,
        json!({"at": at, "expected": words, "found": found}),
        "{shown}"
    );
}

/// Every body that the formats' reader of `start`, of `read` or of `message` refuses is refused first, `malformed` at its place with what was found there: by its call's published schema, in the validator's words, and, of a label's text past a value's bound, by the run's labels' own judgment, in the words of a label's text.
///
/// Scenario: for each refusal of the three readers, a body that holds it, as `REFUSED` lists them: no `workflow`, or one that is null, a number or no workflow's name; a member that the call does not take; an `event`, a `key`, `labels` or a `trigger` that is null or of another form; a key that is empty; a label's name that is not a label's, its text that is no text, and its text with U+0000 at its start, inside it and at its end; no `run`, or one that is null or a number; an `after` that is null, 0, below 0, with a fraction, a text, past 64 bits, written whole and as `1e20`, or past 2^53 − 1, the most (types §2.6), as 2^53; a `wait_seconds` that is null, past 60, below 0, with a fraction, or a text; a `wait_seconds` with no `after`; and a `message` with one of its four members left out, a `run` that is a number, an `id` that is null or empty, a `receive` that is null or no name, a member `sender`, and the `node`, the `tag` and the `name` of a message for a process, each beside the receive and the three in its place. Beside them, a label's text one byte past 1,048,576 written as JSON, of letters and of escaped quotes, in a body that the schema passes and in one whose `workflow` is a number. Each is replied to by a server.
///
/// Expected behavior:
/// - the reader refuses each of `REFUSED` and each label's text past the bound;
/// - each is `malformed`, with status 400, at the place and with the kind found that the list says;
/// - its `expected` is the validator's of the call's schema, and, of a label's text past the bound, which the schema passes, the words of a label's text;
/// - a body that the schema refuses is refused there before a label's bound is judged: the one whose `workflow` is a number is `malformed` at `/workflow`, in the validator's words, whatever its label holds.
#[test]
fn every_body_that_a_reader_refuses_is_malformed_at_its_place() {
    for &(call, body, at, found) in REFUSED {
        let body: Value = serde_json::from_str(body).unwrap();
        assert!(!is_read(call, &body), "{body}");
        assert!(expected_by_the_schema(call, &body).is_some(), "{body}");
        malformed_at(call, &body, at, found);
    }
    for written in [Written::Letters, Written::Quotes] {
        let body = json!({"workflow": "orders", "labels": {"team": text_of(1_048_577, written)}});
        assert!(!is_read(Of::Start, &body), "{written:?}");
        assert_eq!(
            expected_by_the_schema(Of::Start, &body),
            None,
            "{written:?}"
        );
        malformed_at(Of::Start, &body, "/labels/team", "string");

        let both = json!({"workflow": 1, "labels": {"team": text_of(1_048_577, written)}});
        assert!(
            expected_by_the_schema(Of::Start, &both).is_some(),
            "{written:?}"
        );
        malformed_at(Of::Start, &both, "/workflow", "number");
    }
}

/// Every body at a bound is read, and the call goes on to its use case: an `after` of 2^53 − 1, the most, which the schema passes (types §2.6), and a label's text of 1,048,576 bytes written as JSON, of letters and of escaped quotes, which the run's labels take.
///
/// Scenario: a server whose space `shop` has `orders` live is asked `read` of a run that was never started after 9007199254740991, and `start` of `orders` with a label whose text JSON writes in 1,048,576 bytes, of letters and of escaped quotes.
///
/// Expected behavior:
/// - the reader reads each, and the schema passes each;
/// - the `read` is `not_found`, since its run is not in the space; and each `start` is `started`.
#[test]
fn a_body_at_each_bound_is_read() {
    let after: Value =
        serde_json::from_str(r#"{"run": "never-started", "after": 9007199254740991}"#).unwrap();
    assert!(is_read(Of::Read, &after));
    assert_eq!(expected_by_the_schema(Of::Read, &after), None);
    assert_eq!(replied(Of::Read, &after).problem().0, "not_found");

    for written in [Written::Letters, Written::Quotes] {
        let body = json!({"workflow": "orders", "labels": {"team": text_of(1_048_576, written)}});
        assert!(is_read(Of::Start, &body), "{written:?}");
        assert_eq!(
            expected_by_the_schema(Of::Start, &body),
            None,
            "{written:?}"
        );
        let reply = replied(Of::Start, &body);
        assert_eq!(reply.status, 200, "{written:?}");
        assert_eq!(reply.json()["verdict"], "started", "{written:?}");
    }
}

/// A workflow's name and a trigger's id hold 63 characters at most, and a start that names either past them is `malformed` (document §1, §2; API §4).
///
/// Scenario: a server whose space `shop` has `orders` live is asked `start` of a workflow named by 63 letters, and by 64; and of `orders` by a trigger named by 63 letters, and by 64.
///
/// Expected behavior:
/// - the reader reads each of 63, the schema passes it, and it is `start_refused`, since nothing of the name is there;
/// - the reader refuses each of 64, and it is `malformed` at the name, in the validator's words.
#[test]
fn a_start_that_names_past_63_characters_is_malformed() {
    let by_workflow = |letters: usize| json!({"workflow": "w".repeat(letters)});
    let by_trigger = |letters: usize| json!({"workflow": "orders", "trigger": "t".repeat(letters)});
    for body in [by_workflow(63), by_trigger(63)] {
        assert!(is_read(Of::Start, &body), "{body}");
        assert_eq!(expected_by_the_schema(Of::Start, &body), None, "{body}");
        assert_eq!(
            replied(Of::Start, &body).problem().0,
            "start_refused",
            "{body}"
        );
    }
    for (body, at) in [(by_workflow(64), "/workflow"), (by_trigger(64), "/trigger")] {
        assert!(!is_read(Of::Start, &body), "{body}");
        assert!(expected_by_the_schema(Of::Start, &body).is_some(), "{body}");
        malformed_at(Of::Start, &body, at, "string");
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
    let past = text_of(1_048_577, Written::Letters);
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

/// A label named twice in a body is refused by access's judge (API §3, step 5), as every key named twice is, before the call reads the body: a client is told where its second naming stands.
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
