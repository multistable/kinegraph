// SPDX-License-Identifier: Apache-2.0
//! The worker's calls, against the schema that the crate writes for them. The values are the runs crate's, whose own test holds the exact JSON that they write.

use access::{ConnectionName, SecretName, Space};
use kinegraph_runs::{Instant, SecretNotFound, SecretWhat};
use serde_json::{Map, Value, json};

use crate::connection_texts::{admitted, refused};
use crate::instant_texts::{ADMITTED as INSTANTS, REFUSED_FOR_CALENDAR, REFUSED_FOR_FORM};
use crate::schemas::{
    complaints_at, complaints_of_at, is_later_case, is_later_word, schema_at, with,
};
use crate::space_texts::{ADMITTED, REFUSED};
use crate::values::written;
use crate::worker_values as calls;

/// Where the crate writes the schema of the worker's calls.
const SCHEMA: &str = "contracts/schemas/worker.v1.json";

/// Returns the complaints of one definition of the schema, read alone, about a value, or why the schema cannot be read.
fn complaints(definition: &str, value: &Value) -> Result<Vec<String>, String> {
    complaints_of_at(SCHEMA, definition, value)
}

/// Returns each body and each reply that the types write, with their attempts in a space, by the definition that states it.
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

/// Returns `schema` with each object that it states closed to a member more, and with no later build's word or case: what this build writes is held to the case of its own, as the readers' definitions take more.
fn known_and_closed(schema: &Value) -> Value {
    let Value::Object(object) = schema else {
        return schema.clone();
    };
    let mut known = Map::new();
    for (keyword, value) in object {
        let value = match (keyword.as_str(), value) {
            ("properties" | "$defs", Value::Object(named)) => (named.iter())
                .map(|(name, member)| (name.clone(), known_and_closed(member)))
                .collect(),
            ("anyOf" | "oneOf", Value::Array(cases)) => (cases.iter())
                .filter(|case| !is_later_word(case) && !is_later_case(case))
                .map(known_and_closed)
                .collect(),
            ("items", item) => known_and_closed(item),
            _ => value.clone(),
        };
        known.insert(keyword.clone(), value);
    }
    if known.contains_key("properties") {
        known
            .entry("additionalProperties")
            .or_insert(Value::Bool(false));
    }
    Value::Object(known)
}

/// What the types write of `beat`'s and `settle`'s replies is in the form of its own case, with no member more and no later word: their definitions come from the readers, which take more.
///
/// Scenario: what `beat` answers with each of its three verdicts, and what `settle` answers with each of its four, are written as JSON and validated against their definitions in `contracts/schemas/worker.v1.json`, each read alone, with each object that the schema states closed to a member more and no later build's word or case left in it.
///
/// Expected behavior:
/// - each passes.
#[test]
fn what_the_types_write_of_a_reply_is_its_own_case_closed() {
    let schema = schema_at(SCHEMA).unwrap();
    let alone = |name: &str| {
        known_and_closed(&json!({
            "$schema": schema["$schema"],
            "$defs": schema["$defs"],
            "$ref": format!("#/$defs/{name}"),
        }))
    };
    let mut written_replies = Vec::new();
    written_replies.extend(calls::beat_replies().map(|reply| ("BeatReply", written(&reply))));
    written_replies.extend(calls::settle_replies().map(|reply| ("SettleReply", written(&reply))));

    for (name, reply) in written_replies {
        let closed = alone(name);
        assert_eq!(
            crate::schemas::complaints(&closed, &reply),
            Ok(Vec::new()),
            "{reply}"
        );
    }
}

/// A body holds no member that its call does not take, and a failure and a violation that a library writes are exact, while a reply is read past a member more, the violation that `settle` answers with among them.
///
/// Scenario: one member more is planted on each body, on a settlement's failure, on a violation judged by `Violation`, on each reply, on an attempt and a secret read in what `take` answers, and on the violation of the reply `violated`; and a violation is set beside `accepted`.
///
/// Expected behavior:
/// - each body, the failure and the violation judged by `Violation` have a complaint;
/// - each reply, the attempt, the secret read, the reply's violation and the reply `accepted` with a violation beside it pass.
#[test]
fn a_body_takes_no_member_more_and_a_reply_is_read_past_one() {
    let space: Space = "team-a".parse().unwrap();
    let [_, _, settle] = calls::settles().map(|settle| written(&settle));
    let [accepted, _, _, violated] = calls::settle_replies().map(|reply| written(&reply));
    let refused = [
        ("Take", written(&calls::take()), ""),
        ("Beat", written(&calls::beat()), ""),
        ("Settle", settle.clone(), ""),
        ("Settle", settle, "/failure"),
        ("Violation", violated["violation"].clone(), ""),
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
        ("SettleReply", violated.clone(), ""),
        ("SettleReply", violated.clone(), "/violation"),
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
    let mut beside = accepted;
    beside["violation"] = violated["violation"].clone();
    assert_eq!(
        complaints("SettleReply", &beside),
        Ok(Vec::new()),
        "{beside}"
    );
}

/// The schema refuses what the pages do not admit in a body or a reply.
///
/// Scenario: what the types write is planted with one fault at a time: a `take` with no kind, a kind with no version, 0 and 101 jobs, a wait of 61 seconds and the protocol 2; an attempt numbered 0, in a space in upper case, with a connection of no character and of 129, a secret named in upper case and by 64 characters, a position that is no pointer, a deadline with an offset and a trace of version `01`; a `beat` with no key; a `beat`, a `settle` with a result and one with a failure, and an attempt that `take` hands out, each numbered 4294967296; a `settle` with both a result and a failure, and with neither; a failure whose error type has one part, that waits -1 seconds, or has no `retryable`; a `beat` and a `settle` answered with a reply whose `verdict` is 1, which is no text; and `settle` answered `violated` with no violation, with a violation that has no `found`, and with one whose place is no pointer.
///
/// Expected behavior:
/// - each has a complaint.
#[test]
fn a_planted_body_or_reply_is_refused() {
    let space: Space = "team-a".parse().unwrap();
    for (definition, planted) in planted_bodies().into_iter().chain(planted_replies(&space)) {
        let found = complaints(definition, &planted);
        assert_ne!(found, Ok(Vec::new()), "{planted}");
    }
}

/// Returns the number one past an attempt's most, 4294967296.
fn past_most() -> Value {
    json!(u64::from(u32::MAX) + 1)
}

/// An attempt's number at its most, 4294967295, passes each definition that names an attempt.
///
/// Scenario: a `beat`, a `settle` with a result and one with a full failure, and what `take` answers, its first attempt, are each written with the attempt 4294967295, and validated against their definitions.
///
/// Expected behavior:
/// - each passes.
#[test]
fn an_attempt_at_its_most_passes_its_definition() {
    let space: Space = "team-a".parse().unwrap();
    let most = Some(json!(u32::MAX));
    let [result, _, failure] = calls::settles().map(|settle| written(&settle));
    let reply = written(&calls::take_reply(&space));
    for (definition, value) in [
        (
            "Beat",
            with(&written(&calls::beat()), "", "attempt", most.clone()),
        ),
        ("Settle", with(&result, "", "attempt", most.clone())),
        ("Settle", with(&failure, "", "attempt", most.clone())),
        ("TakeReply", with(&reply, "/jobs/0", "attempt", most)),
    ] {
        assert_eq!(complaints(definition, &value), Ok(Vec::new()), "{value}");
    }
}

/// Returns the bodies of the test above, each planted with its fault, by the definition that refuses it. The bodies' readers are held to refuse them too, in `protocols::bodies`.
pub(crate) fn planted_bodies() -> Vec<(&'static str, Value)> {
    let take = written(&calls::take());
    let [result, _, failure] = calls::settles().map(|settle| written(&settle));
    let both = failure.get("failure").cloned().unwrap_or_default();
    vec![
        ("Take", with(&take, "", "kinds", Some(json!([])))),
        (
            "Take",
            with(&take, "/kinds", "0", Some(json!("shop.refund"))),
        ),
        ("Take", with(&take, "", "max_jobs", Some(json!(0)))),
        ("Take", with(&take, "", "max_jobs", Some(json!(101)))),
        ("Take", with(&take, "", "wait_seconds", Some(json!(61)))),
        ("Take", with(&take, "", "protocol", Some(json!(2)))),
        ("Beat", with(&written(&calls::beat()), "", "key", None)),
        (
            "Beat",
            with(&written(&calls::beat()), "", "attempt", Some(past_most())),
        ),
        ("Settle", with(&result, "", "attempt", Some(past_most()))),
        ("Settle", with(&failure, "", "attempt", Some(past_most()))),
        ("Settle", with(&result, "", "failure", Some(both))),
        ("Settle", with(&result, "", "result", None)),
        (
            "Settle",
            with(&failure, "/failure", "type", Some(json!("crashed"))),
        ),
        (
            "Settle",
            with(&failure, "/failure", "retry_after_seconds", Some(json!(-1))),
        ),
        ("Settle", with(&failure, "/failure", "retryable", None)),
    ]
}

/// Returns the replies of the test above, each planted with its fault, by the definition that refuses it; a reply whose `verdict` is no text is judged as it stands. The readers of `beat` and `settle` are held to refuse those of their replies too, in `protocols::replies`.
pub(crate) fn planted_replies(space: &Space) -> Vec<(&'static str, Value)> {
    let reply = written(&calls::take_reply(space));
    let violated = written(&calls::settle_replies()[3]);
    let trace = "01-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
    vec![
        (
            "TakeReply",
            with(&reply, "/jobs/0", "attempt", Some(json!(0))),
        ),
        (
            "TakeReply",
            with(&reply, "/jobs/0", "attempt", Some(past_most())),
        ),
        (
            "TakeReply",
            with(&reply, "/jobs/0", "space", Some(json!("Team-A"))),
        ),
        (
            "TakeReply",
            with(&reply, "/jobs/1", "connection", Some(json!(""))),
        ),
        (
            "TakeReply",
            with(
                &reply,
                "/jobs/1",
                "connection",
                Some(json!("x".repeat(129))),
            ),
        ),
        (
            "TakeReply",
            with(&reply, "/jobs/1/secrets/0", "name", Some(json!("A"))),
        ),
        (
            "TakeReply",
            with(
                &reply,
                "/jobs/1/secrets/0",
                "name",
                Some(json!("a".repeat(64))),
            ),
        ),
        (
            "TakeReply",
            with(&reply, "/jobs/1/secrets/0", "at", Some(json!("key"))),
        ),
        (
            "TakeReply",
            with(
                &reply,
                "/jobs/0",
                "deadline",
                Some(json!("2026-12-20T23:00:30+00:00")),
            ),
        ),
        (
            "TakeReply",
            with(&reply, "/jobs/0", "trace", Some(json!(trace))),
        ),
        ("BeatReply", json!({"verdict": 1})),
        ("SettleReply", json!({"verdict": 1})),
        ("SettleReply", with(&violated, "", "violation", None)),
        ("SettleReply", with(&violated, "/violation", "found", None)),
        (
            "SettleReply",
            with(&violated, "/violation", "at", Some(json!("key"))),
        ),
    ]
}

/// A deadline with an offset is refused where it stands. What `take` answers states an attempt as one of the cases of `Job`, and a validator names the attempt, at `/jobs/0`, as matching none of them; the definition of the case names the member.
///
/// Scenario: the first attempt in what `take` answers is given the deadline `2026-12-20T23:00:30+00:00`, and validated against `TakeReply` and, alone, against `EffectJob`.
///
/// Expected behavior:
/// - against `TakeReply`, it has a complaint at `/jobs/0`;
/// - against `EffectJob`, it has one complaint, at `/deadline`.
#[test]
fn a_deadline_with_an_offset_is_refused_where_it_stands() {
    let space: Space = "team-a".parse().unwrap();
    let reply = with(
        &written(&calls::take_reply(&space)),
        "/jobs/0",
        "deadline",
        Some(json!("2026-12-20T23:00:30+00:00")),
    );
    let at = |found: Result<Vec<String>, String>| -> Vec<String> {
        found
            .unwrap_or_default()
            .iter()
            .filter_map(|complaint| complaint.rsplit_once(" at ").map(|(_, at)| at.to_owned()))
            .collect()
    };
    assert_eq!(at(complaints("TakeReply", &reply)), ["/jobs/0"]);
    assert_eq!(
        at(complaints("EffectJob", &reply["jobs"][0])),
        ["/deadline"]
    );
}

/// The details of `secret.not_found`, as a worker's library writes them, pass their definition, and no call takes them.
///
/// Scenario: the details of a secret not found are written by `details()` with each of the four words of `SecretWhat`, and validated against the definition `SecretNotFound` of `contracts/schemas/worker.v1.json`, read alone, and against the schema's root; then the details are planted with the word `drawer`, with one member more, and with no `name`.
///
/// Expected behavior:
/// - each passes `SecretNotFound` and writes its word, and the root, which takes the calls alone, has a complaint about each;
/// - the word `drawer`, the member more and the details with no `name` each have a complaint.
#[test]
fn the_details_of_a_secret_not_found_pass_their_definition() {
    let words = [
        SecretWhat::Folder,
        SecretWhat::Space,
        SecretWhat::File,
        SecretWhat::Text,
    ];

    for what in words {
        let word = match what {
            SecretWhat::Folder => "folder",
            SecretWhat::Space => "space",
            SecretWhat::File => "file",
            SecretWhat::Text => "text",
        };
        let details = Value::Object(
            SecretNotFound {
                name: "shop_key".to_owned(),
                what,
            }
            .details(),
        );
        assert_eq!(details["what"], word);
        assert_eq!(
            complaints("SecretNotFound", &details),
            Ok(Vec::new()),
            "{details}"
        );
        assert_ne!(complaints_at(SCHEMA, &details), Ok(Vec::new()), "{details}");
    }
    let planted = [
        json!({"name": "shop_key", "what": "drawer"}),
        json!({"name": "shop_key", "what": "file", "note": "one more"}),
        json!({"what": "file"}),
    ];
    for details in planted {
        assert_ne!(
            complaints("SecretNotFound", &details),
            Ok(Vec::new()),
            "{details}"
        );
    }
}

/// The readers of a secret's name and of a connection's and the schema's definitions answer alike, over the same texts.
///
/// Scenario: each admitted and each refused text of `space_texts.rs` is read as a secret's name and validated against the definition `SecretName` of `contracts/schemas/worker.v1.json`, read alone, and each of `connection_texts.rs` likewise as a connection's name against `ConnectionName`.
///
/// Expected behavior:
/// - each admitted text is a name, and passes its definition;
/// - each refused text is none, and has a complaint.
#[test]
fn the_readers_and_the_schema_admit_the_same_names() {
    for text in ADMITTED {
        assert!(text.parse::<SecretName>().is_ok(), "{text:?}");
        assert_eq!(
            complaints("SecretName", &json!(text)),
            Ok(Vec::new()),
            "{text:?}"
        );
    }
    for text in REFUSED {
        assert!(text.parse::<SecretName>().is_err(), "{text:?}");
        assert_ne!(
            complaints("SecretName", &json!(text)),
            Ok(Vec::new()),
            "{text:?}"
        );
    }
    for text in admitted() {
        assert!(text.parse::<ConnectionName>().is_ok(), "{text:?}");
        assert_eq!(
            complaints("ConnectionName", &json!(text)),
            Ok(Vec::new()),
            "{text:?}"
        );
    }
    for text in refused() {
        assert!(text.parse::<ConnectionName>().is_err(), "{text:?}");
        assert_ne!(
            complaints("ConnectionName", &json!(text)),
            Ok(Vec::new()),
            "{text:?}"
        );
    }
}

/// The reader of an instant and the schema's definition answer alike over the texts of a form, and the definition takes a text of the form that names no instant, since a pattern cannot know the calendar.
///
/// Scenario: each text of `instant_texts.rs` is read as an instant and validated against the definition `Instant` of `contracts/schemas/worker.v1.json`, read alone: the admitted, those refused for their form, among them one with a closing line feed, and those refused for the calendar.
///
/// Expected behavior:
/// - each admitted text is an instant, and passes the definition;
/// - each text refused for its form is none, and has a complaint, the one with a closing line feed among them, since this validator's `$` is the end of the text;
/// - each text refused for the calendar is none, and passes the definition all the same: the reader refuses it, and the pattern cannot.
#[test]
fn the_reader_and_the_schema_admit_the_same_instants() {
    for text in INSTANTS {
        assert!(text.parse::<Instant>().is_ok(), "{text:?}");
        assert_eq!(
            complaints("Instant", &json!(text)),
            Ok(Vec::new()),
            "{text:?}"
        );
    }
    for text in REFUSED_FOR_FORM {
        assert!(text.parse::<Instant>().is_err(), "{text:?}");
        assert_ne!(
            complaints("Instant", &json!(text)),
            Ok(Vec::new()),
            "{text:?}"
        );
    }
    for text in REFUSED_FOR_CALENDAR {
        assert!(text.parse::<Instant>().is_err(), "{text:?}");
        assert_eq!(
            complaints("Instant", &json!(text)),
            Ok(Vec::new()),
            "{text:?}"
        );
    }
}
