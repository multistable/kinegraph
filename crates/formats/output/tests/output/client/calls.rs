// SPDX-License-Identifier: Apache-2.0
//! The three calls that a client makes of runs, `start`, `read` and `message`, against the schemas that the crate writes for them, one file for each call. The values are the runs crate's, whose own test holds the exact JSON that they write.

use serde_json::{Value, json};

use crate::client_values as values;
use crate::schemas::{complaints_at, complaints_of_at, schema_at, with};
use crate::values::written;

/// Where the crate writes the schema of `start`.
const START: &str = "contracts/schemas/start.v1.json";

/// Where the crate writes the schema of `read`.
const READ: &str = "contracts/schemas/read.v1.json";

/// Where the crate writes the schema of `message`.
const MESSAGE: &str = "contracts/schemas/message.v1.json";

/// Returns each body and each reply that the types write, by the file and the definition that state it.
fn every_value() -> Vec<(&'static str, &'static str, Value)> {
    let mut values = vec![
        (START, "Start", written(&values::bare_start())),
        (START, "Start", written(&values::start())),
    ];
    values.extend(values::start_replies().map(|reply| (START, "StartReply", written(&reply))));
    values.extend(values::reads().map(|asked| (READ, "Read", written(&asked))));
    values.extend(values::read_replies().map(|reply| (READ, "ReadReply", written(&reply))));
    values.extend(values::payloads().map(|payload| {
        let sent = written(&values::message(payload));
        (MESSAGE, "MessageBody", sent)
    }));
    let longest = json!("\u{1d11e}".repeat(128));
    let sent = with(
        &written(&values::message(Value::Null)),
        "",
        "id",
        Some(longest),
    );
    values.push((MESSAGE, "MessageBody", sent));
    values
        .extend(values::message_replies().map(|reply| (MESSAGE, "MessageReply", written(&reply))));
    values
}

/// What the types write passes the definition of its own, and its file's root.
///
/// Scenario: a `start` bare and with every member given, what `start` answers with each verdict, a `read` of the whole record, of an update and of an update held, what `read` answers with a whole record and with an update in which nothing changed, a `message` that carries an object, a list, a text, a number and null, one whose id is 128 characters, the most, each of which UTF-8 writes in four bytes, and what `message` answers with each verdict, are written as JSON and validated against their definitions in `contracts/schemas/start.v1.json`, `contracts/schemas/read.v1.json` and `contracts/schemas/message.v1.json`, each read alone, and against the file's root.
///
/// Expected behavior:
/// - each passes its definition;
/// - each passes its file's root.
#[test]
fn what_the_types_write_passes_its_definition() {
    for (file, definition, value) in every_value() {
        assert_eq!(
            complaints_of_at(file, definition, &value),
            Ok(Vec::new()),
            "{definition}: {value}"
        );
        assert_eq!(complaints_at(file, &value), Ok(Vec::new()), "{value}");
    }
}

/// Each answer to a `message` is titled with its sum's name and its verdict, by which a model in another language names it, and the later one with the sum's name and `Later`.
///
/// Scenario: the definition `MessageReply` of each file that holds it, the call's own and a rehearsal's, is read.
///
/// Expected behavior:
/// - the titles of its cases are those of the seven verdicts, in the order of foundations §2.5, and then the later one's.
#[test]
fn each_answer_to_a_message_is_titled_by_its_verdict() {
    let expected = [
        "MessageReplyRunEnded",
        "MessageReplyNoReceive",
        "MessageReplyViolated",
        "MessageReplyDuplicate",
        "MessageReplyTaken",
        "MessageReplyFull",
        "MessageReplyAdmitted",
        "MessageReplyLater",
    ];
    for file in [MESSAGE, "contracts/schemas/rehearsal.v1.json"] {
        let schema = schema_at(file).unwrap_or_default();
        let cases = schema["$defs"]["MessageReply"]["anyOf"].as_array().cloned();
        let titled: Vec<Value> = (cases.iter().flatten())
            .map(|case| case["title"].clone())
            .collect();
        assert_eq!(titled, expected.map(Value::from), "{file}");
    }
}

/// Returns each reply that the types write with what a later build may add to it: a member more, and a receipt in `receipts`, a list that this build writes empty, each by the file and the definition that state it.
fn replies_with_more() -> Vec<(&'static str, &'static str, Value)> {
    let [started, _] = values::start_replies().map(|reply| written(&reply));
    let [record, _] = values::read_replies().map(|reply| written(&reply));
    let mut more = (values::message_replies())
        .map(|reply| {
            let more = with(&written(&reply), "", "later", Some(json!(1)));
            (MESSAGE, "MessageReply", more)
        })
        .to_vec();
    more.extend([
        (
            START,
            "StartReply",
            with(&started, "", "later", Some(json!(1))),
        ),
        (
            READ,
            "ReadReply",
            with(&record, "", "later", Some(json!(1))),
        ),
        (
            READ,
            "ReadReply",
            with(&record, "/run", "later", Some(json!(1))),
        ),
        (
            READ,
            "ReadReply",
            with(
                &record,
                "/firings/0/attempts/0/failure",
                "later",
                Some(json!(1)),
            ),
        ),
        (
            READ,
            "ReadReply",
            with(&record, "", "receipts", Some(json!([{"receipt": "p-1"}]))),
        ),
    ]);
    more
}

/// Returns the body of a `message` with one fault at a time, each by the file and the definition that state it: without each of its members; an empty id, and one of 129 characters; a receive that is no name; a member more; and the members of a message for a process in place of its receive.
fn planted_messages() -> Vec<(&'static str, &'static str, Value)> {
    let sent = written(&values::message(json!({"cents": 150})));
    let mut planted: Vec<Value> = ["run", "id", "receive", "payload"]
        .iter()
        .map(|member| with(&sent, "", member, None))
        .collect();
    let mut process = with(&sent, "", "receive", None);
    for (member, text) in [("node", "chat"), ("tag", "[]"), ("name", "said")] {
        process = with(&process, "", member, Some(json!(text)));
    }
    planted.extend([
        with(&sent, "", "id", Some(json!(""))),
        with(&sent, "", "id", Some(json!("m".repeat(129)))),
        with(&sent, "", "receive", Some(json!("the payment"))),
        with(&sent, "", "sender", Some(json!("dev"))),
        process,
    ]);
    (planted.into_iter())
        .map(|value| (MESSAGE, "MessageBody", value))
        .collect()
}

/// A body holds no member that its call does not take, nor one in another form than its page gives; a reply is read past a member more.
///
/// Scenario: bodies that the types write are planted with one fault at a time and validated against their definitions: a `start` with a member more, with no workflow, with a workflow `Refunds`, with an event that is a list, with an empty key, with a label named `Team`, with a label whose text is a number, with a trigger `by hand`, and with an event that is null; a `read` held with no `after`, one held for 61 seconds, one after 0, and one with a member more; a `message` without each of its members, with an empty id, with an id of 129 characters, with a receive `the payment`, with a member `sender`, and for a process, with `node`, `tag` and `name` in place of its receive. Then each reply is given a member more, and the run's own fields in what `read` answers too, and the failure of the first attempt of its first firing; and what `read` answers is given a receipt in `receipts`, a list that this build writes empty and a later one writes parts in.
///
/// Expected behavior:
/// - each planted body has a complaint;
/// - each reply with a member more passes, and so does the reply with a receipt.
#[test]
fn a_body_takes_no_member_more_and_a_reply_is_read_past_one() {
    let start = written(&values::start());
    let [whole, after, held] = values::reads().map(|asked| written(&asked));
    let planted = [
        (START, "Start", with(&start, "", "labels2", Some(json!({})))),
        (START, "Start", with(&start, "", "workflow", None)),
        (
            START,
            "Start",
            with(&start, "", "workflow", Some(json!("Refunds"))),
        ),
        (START, "Start", with(&start, "", "event", Some(json!([])))),
        (START, "Start", with(&start, "", "key", Some(json!("")))),
        (
            START,
            "Start",
            with(&start, "/labels", "Team", Some(json!("billing"))),
        ),
        (
            START,
            "Start",
            with(&start, "/labels", "team", Some(json!(1))),
        ),
        (
            START,
            "Start",
            with(&start, "", "trigger", Some(json!("by hand"))),
        ),
        (START, "Start", with(&start, "", "event", Some(Value::Null))),
        (READ, "Read", with(&held, "", "after", None)),
        (
            READ,
            "Read",
            with(&held, "", "wait_seconds", Some(json!(61))),
        ),
        (READ, "Read", with(&after, "", "after", Some(json!(0)))),
        (READ, "Read", with(&whole, "", "follow", Some(json!(true)))),
    ];
    for (file, definition, value) in planted.into_iter().chain(planted_messages()) {
        assert_ne!(
            complaints_of_at(file, definition, &value),
            Ok(Vec::new()),
            "{definition}: {value}"
        );
    }

    for (file, definition, value) in replies_with_more() {
        assert_eq!(
            complaints_of_at(file, definition, &value),
            Ok(Vec::new()),
            "{definition}: {value}"
        );
    }
}
