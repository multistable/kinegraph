// SPDX-License-Identifier: Apache-2.0
//! What a message is answered: what the machine made of it, once the step that takes it is kept, so that the record read at the answer holds the message; and `run_ended`, with nothing of it kept, of a run that has ended. Each case here runs over `SQLite`, and over Postgres by `ended/on_postgres.rs`.

use kept_live_runs::KeptLiveRuns as _;
use runs::record::Status;
use runs::{
    Found, MessageReply, MessageVerdict, Occurrence, Pointer, Sender, SettleReply, Violation,
};
use serde_json::{Value, json};

use super::{asking, judged, message, nudge, refunded, refunds, sent, server};
use crate::driver::handed;
use crate::kept::Over;
use crate::limits::after;
use crate::shop;

/// A message is answered, once its step is kept, with what the machine made of it, by each verdict that a live run gives, and the record read at the answer holds the message with who sent it, its verdict and its payload.
///
/// Scenario: a run with a receive of any number of messages that hold an order, one of one message and one of two is sent ten messages in turn, each once the one before it is answered: an order's, and the same id again by another sender; one for no receive; one whose order is a number, by that other, and the same id again with a text; two for the receive of one; and one, then another and a third, for the receive of two. The record is read at each answer, before the test gives the thread back to the runtime.
///
/// Expected behavior:
/// - they are answered `admitted`, `duplicate`, `no_receive`, `violated` with where its order does not pass, `admitted`, `admitted`, `taken`, `admitted`, `admitted` and `full`;
/// - at each answer the record holds every message sent until then, in the order sent, each with its id, its sender, its verdict and, unless it was admitted, its payload, the last one added by the record's last write;
/// - the run has a refund for each of the two orders admitted.
#[test]
fn a_message_is_answered_with_what_the_machine_made_of_it() {
    each_verdict_is_answered(&Over::Sqlite);
}

/// Returns each message that [`each_verdict_is_answered`] sends, in order: its id, its receive, its payload and its sender, with what it is answered.
fn rows() -> Vec<([&'static str; 3], Value, MessageReply)> {
    let violation = Violation {
        at: Pointer::root().key("order"),
        expected: "text".to_owned(),
        found: Found::Number,
    };
    vec![
        (
            ["m1", "nudge", "ci-bot"],
            json!({"order": "o1"}),
            MessageReply::Admitted,
        ),
        (
            ["m1", "nudge", "ada"],
            json!({"order": "o2"}),
            MessageReply::Duplicate,
        ),
        (
            ["m2", "nobody", "ci-bot"],
            json!(null),
            MessageReply::NoReceive,
        ),
        (
            ["m3", "nudge", "ada"],
            json!({"order": 5}),
            MessageReply::Violated { violation },
        ),
        (
            ["m3", "nudge", "ada"],
            json!({"order": "o3"}),
            MessageReply::Admitted,
        ),
        (["f1", "once", "ci-bot"], json!([1]), MessageReply::Admitted),
        (["f2", "once", "ci-bot"], json!("late"), MessageReply::Taken),
        (["s1", "twice", "ci-bot"], json!(1), MessageReply::Admitted),
        (["s2", "twice", "ci-bot"], json!(2), MessageReply::Admitted),
        (["s3", "twice", "ada"], json!(3), MessageReply::Full),
    ]
}

/// Holds the runner to answering each of [`rows`] and to what the record holds at each answer, on a server whose store `over` gives.
pub(crate) fn each_verdict_is_answered(over: &Over<'_>) {
    let server = server(over.store());
    over.run(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &asking()).await;
        let _ = runner.idle().await.unwrap();
        let mut held = Vec::new();
        for ([id, receive, sender], payload, reply) in rows() {
            let message = message(id, receive, payload.clone(), sender);
            let answered = sent(&runner, &run, message).await;
            let record = server.record_read(&run).await;
            assert_eq!(answered.as_ref(), Ok(&reply), "{id} for {receive}");
            let kept = (reply != MessageReply::Admitted).then_some(payload);
            held.push((id, sender.to_owned(), reply.verdict(), kept));
            let found: Vec<_> = (record.messages.iter())
                .map(|message| {
                    let Sender::Principal(sender) = &message.sender;
                    let id = message.id.0.as_str();
                    (id, sender.clone(), message.verdict, message.payload.clone())
                })
                .collect();
            assert_eq!(found, held);
            let last = record.messages.last().map(|message| message.changed);
            assert_eq!(last, Some(record.number), "{id} for {receive}");
        }
        assert_eq!(refunds(&server.record_read(&run).await), 2);
    });
}

/// A message of a run that has ended is answered `run_ended`, and nothing of it is kept, whether the run had ended before the message was recorded or ended at a step before the message's own.
///
/// Scenario: a run is sent a message, whose refund a worker is handed, and its wait's timer fires; the worker settles the refund, which ends the run, and a second message is sent before the runner's task goes on, so that it is recorded after the settlement and before the step that takes it; once the run has ended, a third is sent.
///
/// Expected behavior:
/// - the settle is answered `accepted`, and the second message and the third `run_ended`;
/// - the run has completed; its record holds the first message alone, and is as the settlement's step wrote it;
/// - of the third, the store keeps no occurrence.
#[test]
fn a_message_of_a_run_that_has_ended_is_run_ended() {
    messages_of_a_run_that_has_ended(&Over::Sqlite);
}

/// Holds the runner to what [`a_message_of_a_run_that_has_ended_is_run_ended`] says, on a server whose store `over` gives.
pub(crate) fn messages_of_a_run_that_has_ended(over: &Over<'_>) {
    let server = server(over.store());
    over.run(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &asking()).await;
        let _ = runner.idle().await.unwrap();
        let first = sent(&runner, &run, nudge("m1", "o1")).await;
        assert_eq!(first, Ok(MessageReply::Admitted));
        let job = handed(&runner).await.remove(0);
        server.move_to(after(server.now(), 60));
        let _ = runner.idle().await.unwrap();
        let live = server.record_read(&run).await;
        assert_eq!(live.run.status, Status::Running);

        let settled = refunded(&runner, &job);
        let beside = async {
            // The settle is on the queue once its future is made, as `join` polls it first.
            sent(&runner, &run, nudge("m2", "o2")).await
        };
        let (settled, beside) = futures_util::future::join(settled, beside).await;
        assert_eq!(settled, Ok(SettleReply::Accepted));
        assert_eq!(beside, Ok(MessageReply::RunEnded));

        let record = server.record_read(&run).await;
        assert!(record.run.status.has_ended(), "{:?}", record.run.status);
        assert_eq!(judged(&record), [("m1", MessageVerdict::Admitted)]);
        assert_eq!(record.number.get(), live.number.get() + 1);

        let messages = async || {
            let occurrences = server.store.tables().occurrences(&shop(), &run).await;
            (occurrences.unwrap().recorded.iter())
                .filter(|recorded| matches!(recorded.occurrence, Occurrence::Message(_)))
                .count()
        };
        let before = messages().await;
        let third = sent(&runner, &run, nudge("m3", "o3")).await;
        assert_eq!(third, Ok(MessageReply::RunEnded));
        assert_eq!(messages().await, before);
        assert_eq!(server.record_read(&run).await, record);
    });
}
