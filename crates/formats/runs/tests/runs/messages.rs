// SPDX-License-Identifier: Apache-2.0
//! A message: as an occurrence, and what a state holds of the messages that its run took, each written as a literal and read back from it; and what whoever sent one is answered, by each verdict.

use std::num::NonZeroU32;

use found::Found;
use graphs::Name;
use kinegraph_runs::{
    ArrivalId, JudgedMessage, Message, MessageFor, MessageReply, MessageVerdict, Occurrence,
    Sender, State, Violation,
};
use pointer::Pointer;
use serde_json::{Value, json};

use crate::arrivals::NO_ARRIVAL;
use crate::literals::{read, written};

/// Returns what each verdict of foundations §2.5 is answered as, in the page's order, with the word that the page gives the verdict.
fn replies() -> [(MessageReply, &'static str); 7] {
    let violation = Violation {
        at: Pointer::root().key("cents"),
        expected: "\"type\": \"integer\"".to_owned(),
        found: Found::Missing,
    };
    [
        (MessageReply::RunEnded, "run_ended"),
        (MessageReply::NoReceive, "no_receive"),
        (MessageReply::Violated { violation }, "violated"),
        (MessageReply::Duplicate, "duplicate"),
        (MessageReply::Taken, "taken"),
        (MessageReply::Full, "full"),
        (MessageReply::Admitted, "admitted"),
    ]
}

/// A message is written with the id that its sender gave, what it is for, its payload and who sent it; it is read back from that, past a member that it does not know, and refused where one of its own is not there, or where what it is for or who sent it is none that the build knows, or has a second member beside the one that tells it apart.
///
/// Scenario: a message `m1` for the receive `nudge`, from the principal `ana`, is written; its literal is read, and read with a member `note` added; it is read with each of its members but `occurrence` taken out in turn; and it is read with what it is for as a name alone, as a list, as an object of a member that no case has, and with a member `later` beside its own, and with its sender so.
///
/// Expected behavior:
/// - it is written as its literal, under `occurrence` as `message`;
/// - the literal, and the one with a member more, read back as the message;
/// - each other is refused.
#[test]
fn a_message_is_written_as_its_literal_and_read_back_from_it() {
    let message = Occurrence::Message(Message {
        id: ArrivalId("m1".to_owned()),
        r#for: MessageFor::Receive(Name("nudge".to_owned())),
        payload: json!({"cents": 150}),
        sender: Sender::Principal("ana".to_owned()),
    });
    let literal = json!({
        "occurrence": "message",
        "id": "m1",
        "for": {"receive": "nudge"},
        "payload": {"cents": 150},
        "sender": {"principal": "ana"},
    });
    let with = |member: &str, value: Value| {
        let mut changed = literal.clone();
        changed[member] = value;
        changed
    };

    assert_eq!(written(&message), literal);
    assert_eq!(read::<Occurrence>(&literal), Some(message.clone()));
    assert_eq!(
        read::<Occurrence>(&with("note", json!(1))),
        Some(message.clone())
    );
    for member in ["id", "for", "payload", "sender"] {
        let mut without = literal.clone();
        without.as_object_mut().unwrap().remove(member);
        assert_eq!(read::<Occurrence>(&without), None, "{member}");
    }
    for refused in [
        with("for", json!("nudge")),
        with("for", json!(["receive", "nudge"])),
        with("for", json!({"firing": "nudge"})),
        with("for", json!({"receive": "nudge", "later": 1})),
        with("sender", json!("ana")),
        with("sender", json!(["principal", "ana"])),
        with("sender", json!({"edge": "ana"})),
        with("sender", json!({"principal": "ana", "later": 1})),
    ] {
        assert_eq!(read::<Occurrence>(&refused), None, "{refused}");
    }
}

/// Returns the state of a run that took four messages: two that `nudge` admitted, one of an id that was taken, and one that is for no receive.
fn judged() -> Option<State> {
    let mut state: State = serde_json::from_str(NO_ARRIVAL).ok()?;
    let message = |id: &str, verdict| JudgedMessage {
        id: ArrivalId(id.to_owned()),
        verdict,
    };
    state.admitted = [(Name("nudge".to_owned()), NonZeroU32::new(2)?)].into();
    state.messages = vec![
        message("m2", MessageVerdict::Admitted),
        message("m1", MessageVerdict::Admitted),
        message("m2", MessageVerdict::Duplicate),
        message("m3", MessageVerdict::NoReceive),
    ];
    Some(state)
}

/// What a state holds of messages is how many each receive admitted, by the receive's name, and each message's verdict, in the order in which the run took them; it is read back as it was written.
///
/// Scenario: the state of a run of which `nudge` admitted `m2` and then `m1`, and which then took `m2` again and an `m3` that is for no receive, is written, and what it writes is read.
///
/// Expected behavior:
/// - `admitted` is a list of one object, `nudge` with 2, and `messages` lists the four with their ids and their verdicts, in that order;
/// - what was written is read back as the state.
#[test]
fn what_a_state_holds_of_messages_is_written_in_order_and_read_back() {
    let state = judged();
    let literal = state.as_ref().map(written).unwrap();

    assert_eq!(
        literal["admitted"],
        json!([{"receive": "nudge", "admitted": 2}])
    );
    assert_eq!(
        literal["messages"],
        json!([
            {"id": "m2", "verdict": "admitted"},
            {"id": "m1", "verdict": "admitted"},
            {"id": "m2", "verdict": "duplicate"},
            {"id": "m3", "verdict": "no_receive"},
        ])
    );
    assert_eq!(read::<State>(&literal), state);
}

/// What a state holds of messages is refused where this build would not write it so: a state is read only where its value is one that the build writes.
///
/// Scenario: the literal of a state that took messages is read with an `admitted` that is empty, that counts 0, that names a receive twice, and whose receives stand out of the order of their names; and with `messages` empty and with a verdict that the build does not know.
///
/// Expected behavior:
/// - each is refused.
#[test]
fn what_a_state_holds_of_messages_and_is_not_written_so_is_refused() {
    let literal = judged().as_ref().map(written).unwrap();
    let counted = |receive: &str, admitted: u32| json!({"receive": receive, "admitted": admitted});
    for (case, member, value) in [
        ("an empty count", "admitted", json!([])),
        ("a count of 0", "admitted", json!([counted("nudge", 0)])),
        (
            "a receive twice",
            "admitted",
            json!([counted("nudge", 2), counted("nudge", 2)]),
        ),
        (
            "out of order",
            "admitted",
            json!([counted("nudge", 2), counted("ask", 1)]),
        ),
        ("no message", "messages", json!([])),
        (
            "a verdict that the build does not know",
            "messages",
            json!([{"id": "m1", "verdict": "kept"}]),
        ),
    ] {
        let mut changed = literal.clone();
        changed[member] = value;
        assert_eq!(read::<State>(&changed), None, "{case}");
    }
}

/// What whoever sent a message is answered is its verdict, by the word that foundations §2.5 gives it, with the violation beside `violated` alone (API §7.1).
///
/// Scenario: what each of the seven verdicts is answered as is written, and its verdict alone.
///
/// Expected behavior:
/// - each writes its word under `verdict`, and the verdict alone is that word;
/// - `violated` writes the violation under `violation`, and no other writes a member more.
#[test]
fn a_message_s_reply_writes_its_verdict_and_the_violation_of_one_violated() {
    for (reply, word) in replies() {
        let mut expected = json!({"verdict": word});
        if word == "violated" {
            expected["violation"] =
                json!({"at": "/cents", "expected": "\"type\": \"integer\"", "found": "missing"});
        }
        assert_eq!(written(&reply), expected);
        assert_eq!(written(&reply.verdict()), json!(word));
    }
}
