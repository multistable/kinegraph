// SPDX-License-Identifier: Apache-2.0
//! The body of `message`, against API §1 and §7.1: what it writes, and how a server reads it. What its sender is answered is in `messages.rs`.

use graphs::Name;
use kinegraph_runs::{ArrivalId, MessageBody, RunId};
use serde_json::{Value, json};

use crate::client::values::RUN;
use crate::literals::{read, written};
use crate::worker::planting::as_list;

/// Returns the body of a message `m-1` for the receive `payment` that carries `payload`.
fn carrying(payload: Value) -> MessageBody {
    MessageBody {
        run: RunId(RUN.to_owned()),
        id: ArrivalId("m-1".to_owned()),
        receive: Name("payment".to_owned()),
        payload,
    }
}

/// A `message` writes its run, its id, its receive and its payload, any JSON value, and is read back as it was written.
///
/// Scenario: messages that carry an object, a list, a text, a number and null are written as JSON and read back; so is one whose payload is past a value's bound, a text of 1,048,576 characters.
///
/// Expected behavior:
/// - each writes the four members and no other, null among them as the payload null;
/// - each is read back as itself: a payload past the bound is its verdict's to refuse, and no fault of the body's form (types §2.5).
#[test]
fn a_message_writes_what_it_carries_and_is_read_back() {
    for payload in [
        json!({"cents": 150}),
        json!([1, 2]),
        json!("paid"),
        json!(1.5),
        Value::Null,
        json!("a".repeat(1_048_576)),
    ] {
        let sent = carrying(payload.clone());
        let text = written(&sent);
        assert_eq!(
            text,
            json!({"run": RUN, "id": "m-1", "receive": "payment", "payload": payload})
        );
        assert_eq!(read::<MessageBody>(&text), Some(sent));
    }
}

/// A `message` is refused where it lacks a member, holds one in another form than its page gives, or holds one that the call does not take, those of a message for a process among them.
///
/// Scenario: a message's body is planted with one fault at a time and read: without each of its members; a run, an id and a receive each null, and each a number; an empty id; a receive `the payment`, and one of 64 letters; a member `sender`; the members `node`, `tag` and `name`, beside the receive and in its place; and the body written as the list of its members.
///
/// Expected behavior:
/// - each is refused.
#[test]
fn a_message_that_the_server_finds_malformed_is_refused() {
    let whole = written(&carrying(json!({"cents": 150})));
    let members = ["run", "id", "receive", "payload"];
    let mut planted: Vec<(&str, Option<Value>)> = Vec::from(members.map(|member| (member, None)));
    for member in ["run", "id", "receive"] {
        planted.extend([(member, Some(Value::Null)), (member, Some(json!(7)))]);
    }
    planted.extend([
        ("id", Some(json!(""))),
        ("receive", Some(json!("the payment"))),
        ("receive", Some(json!("r".repeat(64)))),
        ("sender", Some(json!("dev"))),
    ]);

    for (member, to) in planted {
        let mut body = whole.clone();
        match to {
            Some(to) => body[member] = to,
            None => {
                body.as_object_mut().unwrap().remove(member);
            }
        }
        assert_eq!(read::<MessageBody>(&body), None, "{body}");
    }
    let mut both = whole.clone();
    both["node"] = json!("chat");
    both["tag"] = json!("[]");
    both["name"] = json!("said");
    let mut process = both.clone();
    process.as_object_mut().unwrap().remove("receive");
    for body in [both, process, as_list(&whole)] {
        assert_eq!(read::<MessageBody>(&body), None, "{body}");
    }
}
