// SPDX-License-Identifier: Apache-2.0
//! A message that has no answer: where the store does not serve one of its writes, kept or not, where the store holds another record of the run, where the run is set aside, where the limits are not read, and where the task has ended; what each says to the sender, and what becomes of the message, which is taken once at most, whoever sends it again. And what the server's lines say of it, which is nothing of the message itself (security §4).

use at_once::at_once;
use kept_live_runs::{NotRecorded, NotStepped};
use kept_runs::NotRead;
use kinegraph_runner_local::{LocalRunner, NotAnswered};
use log::Level;
use runs::{MessageReply, MessageVerdict, RunId};
use serde_json::json;

use super::{asking, judged, message, nudge, refunds, sent, server};
use crate::kept::Store;
use crate::limits::{after, warned};
use crate::plants::{Method, Plant};
use crate::said::{listen, said_with};
use crate::{Server, on_one_thread};

/// Returns a server whose run of [`asking`] waits, with its runner and the run.
async fn waiting() -> (Server, LocalRunner, RunId) {
    let server = server(Store::default());
    let (runner, _task) = server.going();
    let run = server.start(&runner, &asking()).await;
    let _ = runner.idle().await.unwrap();
    (server, runner, run)
}

/// A message that the store did not serve is answered unavailable, and is taken once: by the run's next step where the store kept it, and not at all where it did not; so the same message sent again is answered as that says.
///
/// Scenario: apart, each on a server of its own, a run waits and is sent an order's message, where the store does not serve the message's record, having kept nothing or having kept it; where it does not serve the step that takes it, having kept nothing or having kept it; and where it refuses that step as made from another record than the one that it holds. The same message is then sent again, and the clock moved on by less than the run's wait.
///
/// Expected behavior:
/// - the first is answered unavailable, in every case;
/// - the second is answered `admitted` where nothing of the first was recorded, and else `duplicate`;
/// - the record holds the message as admitted once, and the run has one refund.
#[test]
fn a_message_that_the_store_did_not_serve_is_taken_once_at_most() {
    let (unserved, other) = (NotStepped::Unavailable, NotStepped::OtherRecord);
    let rows = [
        (
            Method::RecordMessage,
            Plant::Messaged(NotRecorded::Unavailable),
            MessageReply::Admitted,
        ),
        (
            Method::RecordMessage,
            Plant::AnswerLost,
            MessageReply::Duplicate,
        ),
        (
            Method::Step,
            Plant::Stepped(unserved),
            MessageReply::Duplicate,
        ),
        (Method::Step, Plant::AnswerLost, MessageReply::Duplicate),
        (Method::Step, Plant::Stepped(other), MessageReply::Duplicate),
    ];
    for (method, plant, again) in rows {
        on_one_thread(async {
            let at = format!("{plant:?} at {method:?}");
            let (server, runner, run) = waiting().await;
            let next = server.store.calls(method) + 1;
            server.store.plant(method, next, plant);
            let first = sent(&runner, &run, nudge("m1", "o1")).await;
            assert_eq!(first, Err(NotAnswered::Unavailable), "{at}");
            let second = sent(&runner, &run, nudge("m1", "o1")).await;
            assert_eq!(second, Ok(again.clone()), "{at}");
            server.move_to(after(server.now(), 59));
            let _ = runner.idle().await.unwrap();
            let mut expected = vec![("m1", MessageVerdict::Admitted)];
            if again == MessageReply::Duplicate {
                expected.push(("m1", MessageVerdict::Duplicate));
            }
            let record = server.record(&run);
            assert_eq!(judged(&record), expected, "{at}");
            assert_eq!(refunds(&record), 1, "{at}");
        });
    }
}

/// A message of a run that is set aside, or whose own call sets it aside, is answered unreadable; what was recorded of it is taken once a server starts again.
///
/// Scenario: apart, each on a server of its own, a run waits and is sent an order's message, where the store cannot read back what it holds of the run as it records the message, and where it cannot as it keeps the step that takes it; a second message is then sent to the run, which is set aside; and then a second server starts over the store, with no fault, and is sent the first message again.
///
/// Expected behavior:
/// - the first message and the second are answered unreadable;
/// - nothing of the second is recorded;
/// - the second server answers `admitted` where nothing of the first was recorded, and `duplicate` where it was, and the record holds the first as admitted once.
#[test]
fn a_message_of_a_run_that_is_set_aside_is_unreadable() {
    let rows = [
        (
            Method::RecordMessage,
            Plant::Messaged(NotRecorded::Unreadable),
            MessageReply::Admitted,
        ),
        (
            Method::Step,
            Plant::Stepped(NotStepped::Unreadable),
            MessageReply::Duplicate,
        ),
    ];
    for (method, plant, again) in rows {
        on_one_thread(async {
            let (server, runner, run) = waiting().await;
            let next = server.store.calls(method) + 1;
            server.store.plant(method, next, plant);
            for id in ["m1", "m2"] {
                let answer = sent(&runner, &run, nudge(id, "o1")).await;
                assert_eq!(answer, Err(NotAnswered::Unreadable), "{id}, {method:?}");
            }
            let server = server.again();
            let (runner, _task) = server.going();
            let second = sent(&runner, &run, nudge("m1", "o1")).await;
            assert_eq!(second, Ok(again.clone()), "{method:?}");
            let mut expected = vec![("m1", MessageVerdict::Admitted)];
            if again == MessageReply::Duplicate {
                expected.push(("m1", MessageVerdict::Duplicate));
            }
            assert_eq!(judged(&server.record(&run)), expected, "{method:?}");
        });
    }
}

/// A message is answered unavailable, and nothing of it is recorded, while the limits are not read, since one that came by then is settled before it; once the store serves the read, a message is taken.
///
/// Scenario: a run waits, whose refund for an order that it was sent is at its limit 300 seconds on; the clock is moved there, where the store does not serve the read of the limits, to the task as it wakes and to a message sent then; the message is then sent again.
///
/// Expected behavior:
/// - the first is answered unavailable, and the store keeps no message but the order's;
/// - the second is answered `run_ended`, as the limit has failed the run.
#[test]
fn a_message_while_the_limits_are_not_read_is_unavailable() {
    on_one_thread(async {
        let (server, runner, run) = waiting().await;
        let first = sent(&runner, &run, nudge("m1", "o1")).await;
        assert_eq!(first, Ok(MessageReply::Admitted));
        let asked = server.now();
        server.move_to(after(asked, 60));
        let _ = runner.idle().await.unwrap();
        let recorded = server.store.calls(Method::RecordMessage);
        let read = server.store.calls(Method::Limits);
        for number in [read + 1, read + 2] {
            let plant = Plant::Unread(NotRead::Unavailable);
            server.store.plant(Method::Limits, number, plant);
        }
        server.move_to(after(asked, 300));
        let unread = sent(&runner, &run, nudge("m2", "o2")).await;
        assert_eq!(unread, Err(NotAnswered::Unavailable));
        assert_eq!(server.store.calls(Method::RecordMessage), recorded);
        let again = sent(&runner, &run, nudge("m2", "o2")).await;
        assert_eq!(again, Ok(MessageReply::RunEnded));
    });
}

/// A message of a runner whose task has ended is answered unavailable, and so is one that the task had not answered as it ended.
///
/// Scenario: a run waits; it is sent a message, and before the task goes on, the task is ended by force; then it is sent a second.
///
/// Expected behavior:
/// - both are answered unavailable, and nothing of either is recorded.
#[test]
fn a_message_of_a_task_that_has_ended_is_unavailable() {
    let server = server(Store::default());
    on_one_thread(async {
        let (runner, task) = server.going();
        let run = server.start(&runner, &asking()).await;
        let _ = runner.idle().await.unwrap();
        let asked = sent(&runner, &run, nudge("m1", "o1"));
        task.abort();
        assert!(task.await.is_err());
        assert_eq!(asked.await, Err(NotAnswered::Unavailable));
        let after = at_once(sent(&runner, &run, nudge("m2", "o2")));
        assert_eq!(after, Some(Err(NotAnswered::Unavailable)));
        assert_eq!(server.store.calls(Method::RecordMessage), 0);
    });
}

/// No line of the server holds a message's id or anything of its payload, whatever becomes of it: a line says which run a call was not served for, or why it is set aside, and no more (security §4).
///
/// Scenario: apart, each on a server of its own, a run waits and is sent a message whose id and whose payload are texts that nothing else here holds: admitted; of a payload that does not pass; for no receive; where the store does not serve its record, and its step; and where it cannot read back what it holds of the run as it records it, and as it keeps its step.
///
/// Expected behavior:
/// - no line that was said, at any level, holds the message's id, the order, or the name of the receive;
/// - where the store did not serve the call, one line is said at `warn` that names the run and its space; where the run is set aside, one at `error`.
#[test]
fn no_line_holds_anything_of_a_message() {
    listen();
    let rows = [
        (None, 0, 0),
        (
            Some((
                Method::RecordMessage,
                Plant::Messaged(NotRecorded::Unavailable),
            )),
            1,
            0,
        ),
        (
            Some((Method::Step, Plant::Stepped(NotStepped::Unavailable))),
            1,
            0,
        ),
        (
            Some((
                Method::RecordMessage,
                Plant::Messaged(NotRecorded::Unreadable),
            )),
            0,
            1,
        ),
        (
            Some((Method::Step, Plant::Stepped(NotStepped::Unreadable))),
            0,
            1,
        ),
    ];
    let (id, order, receive) = ("quiet-id", "quiet-order", "quiet_receive");
    for (fault, warnings, errors) in rows {
        on_one_thread(async {
            let (server, runner, run) = waiting().await;
            if let Some((method, plant)) = fault.clone() {
                let next = server.store.calls(method) + 1;
                server.store.plant(method, next, plant);
            }
            let _ = sent(&runner, &run, nudge(id, order)).await;
            for (receive, payload) in [
                ("nudge", json!({"order": [order]})),
                (receive, json!(order)),
            ] {
                let _ = sent(&runner, &run, message(id, receive, payload, "ada")).await;
            }
            let _ = runner.idle().await.unwrap();
            assert_eq!(warned(&run), warnings, "{fault:?}");
            let said = (said_with(&run.0).into_iter())
                .filter(|(level, _)| *level == Level::Error)
                .count();
            assert_eq!(said, errors, "{fault:?}");
        });
    }
    for text in [id, order, receive] {
        assert_eq!(said_with(text), Vec::new());
    }
}
