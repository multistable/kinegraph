// SPDX-License-Identifier: Apache-2.0
//! A message whose server is ended by force at one of its two writes, its record and the step that takes it, before the store keeps the write or after it kept it and before it is answered (local §6, J1 and J2 of §8): what was recorded is taken once by the server that starts again, and what was not is not there. Each case runs over `SQLite` here, and over Postgres by `ended/on_postgres.rs`.

use std::pin::pin;

use futures_util::future::select;
use kinegraph_runner_local::NotAnswered;
use runs::{MessageReply, MessageVerdict};

use super::{asking, judged, nudge, refunds, sent, server};
use crate::kept::Over;
use crate::plants::{Ending, Method};

/// A message whose server is ended at either of its two writes, before the store keeps it or after, is taken once where it was recorded and not at all where it was not, and the same message sent to the next server is answered as that says.
///
/// Scenario: for each of the two writes, the message's record and the step that takes it, and each of the two endings: a run waits, and is sent an order's message; its server is ended by force at that write; a second server starts over the store, and is sent the same message.
///
/// Expected behavior:
/// - the first sender is answered unavailable;
/// - the second is answered `admitted` where the record was not kept, and `duplicate` where it was;
/// - the record holds the message as admitted once, and the run has one refund of it.
#[test]
fn a_message_whose_server_is_ended_is_taken_once() {
    ended_at_a_message(&Over::Sqlite);
}

/// Holds the runner to what [`a_message_whose_server_is_ended_is_taken_once`] says, over the stores that `over` gives.
pub(crate) fn ended_at_a_message(over: &Over<'_>) {
    let rows = [
        (
            Method::RecordMessage,
            Ending::Before,
            MessageReply::Admitted,
        ),
        (
            Method::RecordMessage,
            Ending::After,
            MessageReply::Duplicate,
        ),
        (Method::Step, Ending::Before, MessageReply::Duplicate),
        (Method::Step, Ending::After, MessageReply::Duplicate),
    ];
    for (method, ending, again) in rows {
        let at = format!("{ending:?} {method:?}");
        let first = server(over.store());
        over.run(async {
            let (runner, task) = first.going();
            let run = first.start(&runner, &asking()).await;
            let _ = runner.idle().await.unwrap();
            // The run's first step was the server's first write: the message's record is the second, and its step the third.
            let write = if method == Method::Step { 3 } else { 2 };
            first.store.end_at(write, ending);
            let mut answer = pin!(sent(&runner, &run, nudge("m1", "o1")));
            let _ = select(answer.as_mut(), pin!(first.store.ended())).await;
            assert!(first.store.was_ended(), "{at}");
            task.abort();
            assert!(task.await.is_err(), "{at}");
            assert_eq!(answer.await, Err(NotAnswered::Unavailable), "{at}");

            let second = first.again();
            let (runner, _task) = second.going();
            let answer = sent(&runner, &run, nudge("m1", "o1")).await;
            assert_eq!(answer, Ok(again.clone()), "{at}");
            let record = second.record_read(&run).await;
            let mut expected = vec![("m1", MessageVerdict::Admitted)];
            if again == MessageReply::Duplicate {
                expected.push(("m1", MessageVerdict::Duplicate));
            }
            assert_eq!(judged(&record), expected, "{at}");
            assert_eq!(refunds(&record), 1, "{at}");
        });
    }
}
