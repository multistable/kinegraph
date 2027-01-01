// SPDX-License-Identifier: Apache-2.0
//! A message as a run's record holds it (record §2.5): what each verdict's writes, and how its parts are kept and read back.

use kinegraph_runs::record::{Message, NotARecord, PartKind, Record};
use serde_json::{Value, json};

use super::record_values as values;
use crate::literals::written;

/// Returns the record of a running run that took each message of [`values::messages`], in that order.
fn record() -> Record {
    Record {
        messages: values::messages().into(),
        ..values::record(values::running_run())
    }
}

/// A message writes each member of record §2.5, its payload but where a receive admitted it, whose payload is the token's.
///
/// Scenario: a message of each verdict that a live run gives, each for `nudge` but the one that is for no receive, is written as JSON, the last of them with a payload that is null.
///
/// Expected behavior:
/// - each is exactly its id, what it is for, who sent it, its verdict, `at`, its payload and `changed`, the null payload written as null;
/// - the one that was admitted has no `payload`.
#[test]
fn a_message_writes_what_it_is_for_its_sender_its_verdict_and_its_payload() {
    let message = |id: &str, receive: &str, verdict: &str| {
        json!({
            "id": id,
            "for": {"receive": receive},
            "sender": {"principal": "ana"},
            "verdict": verdict,
            "at": "2026-12-22T09:30:00Z",
            "changed": 2,
        })
    };
    let with = |mut message: Value, payload: Value| {
        message["payload"] = payload;
        message
    };
    assert_eq!(
        values::messages().map(|message| written(&message)),
        [
            message("m1", "nudge", "admitted"),
            with(
                message("m2", "nowhere", "no_receive"),
                json!({"cents": 150})
            ),
            with(message("m3", "nudge", "violated"), json!({"cents": "ten"})),
            with(message("m1", "nudge", "duplicate"), json!({"cents": 150})),
            with(message("m4", "once", "taken"), json!({"cents": 150})),
            with(message("m5", "nudge", "full"), Value::Null),
        ]
    );
}

/// A record's messages are kept each as a part named by its position among them, since two may have one id, and read back in that order, a payload that is null as null.
///
/// Scenario: the parts of a record with a message of each verdict that a live run gives, the first and the fourth of one id, are made, and read back as given and reversed; then with the last message left out; then with the places of the first two swapped, and with the first named by its id.
///
/// Expected behavior:
/// - after the run, the firings and the token stand the six messages, each of kind `messages`, its name and its place its position in twenty digits, changed at 2;
/// - they read back as the record, whatever their order;
/// - the last left out, they read as the record of the five before it;
/// - each of the other two is `Misplaced` of `messages`.
#[test]
fn a_record_s_messages_are_kept_by_their_positions_and_read_back_in_order() {
    let record = record();
    let parts = record.parts();
    let read = |parts: &[_]| Record::from_parts(record.number, parts);
    let kept: Vec<_> = (parts.iter().skip(4))
        .map(|part| {
            (
                part.kind.clone(),
                part.name.as_str(),
                part.place.as_str(),
                part.changed.get(),
            )
        })
        .collect();
    let places: Vec<String> = (0..6).map(|position| format!("{position:020}")).collect();
    let expected: Vec<_> = (places.iter())
        .map(|place| (PartKind::MESSAGES, place.as_str(), place.as_str(), 2))
        .collect();
    assert_eq!(kept, expected);

    let reversed: Vec<_> = parts.iter().rev().cloned().collect();
    assert_eq!(read(&parts), Ok(record.clone()));
    assert_eq!(read(&reversed), Ok(record.clone()));
    let five: Vec<Message> = record.messages[..5].to_vec();
    assert_eq!(read(&parts[..9]).map(|record| record.messages), Ok(five));

    let mut swapped = parts.clone();
    (swapped[4].place, swapped[5].place) = (parts[5].place.clone(), parts[4].place.clone());
    let mut named = parts.clone();
    named[4].name = "m1".to_owned();
    for misplaced in [swapped, named] {
        assert_eq!(
            read(&misplaced),
            Err(NotARecord::Misplaced(PartKind::MESSAGES))
        );
    }
}
