// SPDX-License-Identifier: Apache-2.0
//! `message` hands a live run's message to the runner and gives its answer, and answers, with the runner not asked, a message for a run that is not in the space and one for a run that has ended (API §7.1, foundations §2.5).

use access::Space;
use at_once::at_once;
use graphs::Name;
use kept_runs::{KeptRuns as _, NotRead};
use kinegraph_runner::NotAnswered;
use kinegraph_runs::record::{Record, RecordWrite, Status};
use kinegraph_runs::{
    ArrivalId, Edition, Found, Message, MessageFor, MessageReply, Pointer, RunId, Sender, Violation,
};
use kinegraph_starting::NotReplied;
use serde_json::{Value, json};

use crate::planted::RunsFault;
use crate::{AT, PRINCIPAL, Server, instant, shop};

/// Returns a server whose space `shop` has `orders` live, and a run of it.
fn running() -> (Server, RunId) {
    let (server, _) = Server::shop();
    let run = server.started();
    (server, run)
}

/// Returns the body of a message `m-1` to `run` for the receive `payment`, which carries `payload`. Whether the run has such a receive is the runner's to answer.
fn body(run: &RunId, payload: &Value) -> Value {
    json!({"run": run, "id": "m-1", "receive": "payment", "payload": payload})
}

/// Writes in `server`, as its run's runner does, that `run` of `shop` was cancelled at the server's first instant.
fn cancelled(server: &Server, run: &RunId) {
    let kept = at_once(server.runs.parts(&shop(), run, None))
        .unwrap()
        .unwrap()
        .unwrap();
    let mut record = Record::from_parts(kept.number, &kept.parts).unwrap();
    let next = kept.number.checked_add(1).unwrap();
    record.number = next;
    record.run.changed = next;
    record.run.edition = Some(Edition::One);
    record.run.status = Status::Cancelled {
        ended_at: instant(AT),
    };
    let write = RecordWrite::of(&record, Some(kept.number));
    at_once(server.runs.write(&shop(), run, &write))
        .unwrap()
        .unwrap();
}

/// A message for a live run is handed to the runner whole, in the run's space, sent by the principal that asked, and the runner's answer is the reply.
///
/// Scenario: `orders` is started in `shop`; the runner is told one answer at a time, each of the seven verdicts, one with a violation; and a message `m-1` for `payment` that carries `{"cents": 5}` is sent after each.
///
/// Expected behavior:
/// - each reply is what the runner answered, its violation too;
/// - the runner was handed seven messages, each of the run in `shop`, with the id, the receive, the payload and the principal's name.
#[test]
fn a_message_for_a_live_run_is_handed_to_the_runner_and_answered_as_it_answers() {
    let (server, run) = running();
    let replies = [
        MessageReply::RunEnded,
        MessageReply::NoReceive,
        MessageReply::Violated {
            violation: Violation {
                at: Pointer::root().key("cents"),
                expected: "\"minimum\": 10".to_owned(),
                found: Found::Number,
            },
        },
        MessageReply::Duplicate,
        MessageReply::Taken,
        MessageReply::Full,
        MessageReply::Admitted,
    ];
    let payload = json!({"cents": 5});

    for reply in &replies {
        server.runner.replies(Ok(reply.clone()));
        let answered = server.message(&shop(), body(&run, &payload));
        assert_eq!(answered.as_ref(), Ok(reply));
    }

    let handed = Message {
        id: ArrivalId("m-1".to_owned()),
        r#for: MessageFor::Receive(Name("payment".to_owned())),
        payload,
        sender: Sender::Principal(PRINCIPAL.to_owned()),
    };
    assert_eq!(
        server.runner.messages(),
        vec![(shop(), run, handed); replies.len()]
    );
}

/// A message for a run that has ended is answered `run_ended`, and the runner is not asked.
///
/// Scenario: `orders` is started in `shop`, and its run is written as cancelled; the runner is told to answer `admitted`; a message for `payment` is sent.
///
/// Expected behavior:
/// - it is answered `run_ended`;
/// - the runner was handed no message.
#[test]
fn a_message_for_a_run_that_has_ended_is_answered_with_the_runner_not_asked() {
    let (server, run) = running();
    cancelled(&server, &run);
    server.runner.replies(Ok(MessageReply::Admitted));

    assert_eq!(
        server.message(&shop(), body(&run, &json!({"cents": 5}))),
        Ok(MessageReply::RunEnded)
    );
    assert_eq!(server.runner.messages(), []);
}

/// A message for a run that is not kept in the space is not found, and the runner is not asked: a run of another space is answered as one that no start made, whether it is live or has ended.
///
/// Scenario: two runs of `orders` are started in `shop`, one is written as cancelled, and the runner is told to answer `admitted`; a message is sent in `shop` to an id that no start made, and in `depot` to each run.
///
/// Expected behavior:
/// - each is `NotFound`;
/// - the runner was handed no message.
#[test]
fn a_message_for_a_run_not_kept_in_the_space_is_not_found() {
    let (server, live) = running();
    let ended = server.started();
    cancelled(&server, &ended);
    server.runner.replies(Ok(MessageReply::Admitted));
    let depot: Space = "depot".parse().unwrap();
    let unknown = RunId("01a29d16-16ba-7dd3-bce3-196a4c5ea485".to_owned());

    for (space, run) in [(shop(), &unknown), (depot.clone(), &live), (depot, &ended)] {
        assert_eq!(
            server.message(&space, body(run, &Value::Null)),
            Err(NotReplied::NotFound),
            "{run:?}"
        );
    }

    assert_eq!(server.runner.messages(), []);
}

/// What a port or the runner answers a message stands as `Unavailable` or `Unreadable`, and so does a record that this build does not read.
///
/// Scenario: `orders` is started in `shop`; a message is sent while what keeps the runs answers each read as unavailable, and as unreadable, while it gives each part's text back as a JSON array, and, over what keeps the runs whole, while the runner answers each of its two refusals.
///
/// Expected behavior:
/// - each is answered as the list in the test says;
/// - the runner was handed the last two alone.
#[test]
fn a_fault_of_the_store_or_of_the_runner_answers_the_message_as_unavailable_or_unreadable() {
    for (fault, answered) in [
        (
            RunsFault::Reads(NotRead::Unavailable),
            NotReplied::Unavailable,
        ),
        (
            RunsFault::Reads(NotRead::Unreadable),
            NotReplied::Unreadable,
        ),
        (RunsFault::NoObjects, NotReplied::Unreadable),
    ] {
        let (server, run) = running();
        server.runner.replies(Ok(MessageReply::Admitted));
        server.runs.plant(fault);
        assert_eq!(
            server.message(&shop(), body(&run, &json!(1))),
            Err(answered),
            "{fault:?}"
        );
        assert_eq!(server.runner.messages(), [], "{fault:?}");
    }
    let (server, run) = running();
    for (not_answered, answered) in [
        (NotAnswered::Unavailable, NotReplied::Unavailable),
        (NotAnswered::Unreadable, NotReplied::Unreadable),
    ] {
        server.runner.replies(Err(not_answered));
        assert_eq!(
            server.message(&shop(), body(&run, &json!(1))),
            Err(answered)
        );
    }
    assert_eq!(server.runner.messages().len(), 2);
}
