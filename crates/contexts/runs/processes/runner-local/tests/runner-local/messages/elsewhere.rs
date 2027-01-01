// SPDX-License-Identifier: Apache-2.0
//! A message of a run with which another server over the store goes on, as nothing refuses a second server over one store: a server records the message, and before its step of it the other has taken it, has taken it and not the next, or has ended the run. Whoever sent it is answered unavailable, and it is taken once.

use std::pin::pin;

use at_once::at_once;
use kept_live_runs::NotRecorded;
use kinegraph_runner_local::{LocalRunner, NotAnswered};
use runs::record::Status;
use runs::{MessageReply, MessageVerdict, RunId};
use serde_json::json;
use tokio::task::yield_now;

use super::{judged, message, nudge, refunds, sent, waiting};
use crate::limits::after;
use crate::plants::{Method, Plant};
use crate::{Server, on_one_thread};

/// Returns a server whose run of [`asking`](super::asking) waits and is not held by the server's task, which reads it from the store at its next step: the store did not serve the record of a message of it. With it come its runner and the run.
async fn not_held() -> (Server, LocalRunner, RunId) {
    let (server, runner, run) = waiting().await;
    let unserved = Plant::Messaged(NotRecorded::Unavailable);
    server.store.plant(Method::RecordMessage, 1, unserved);
    let answer = sent(&runner, &run, nudge("m0", "o0")).await;
    assert_eq!(answer, Err(NotAnswered::Unavailable));
    (server, runner, run)
}

/// Returns once `server`'s task has asked its store to record the message that it was sent after that of [`not_held`], before the task does anything after it: it gives the thread back after each thing that it does.
async fn recorded(server: &Server) {
    while server.store.calls(Method::RecordMessage) < 2 {
        yield_now().await;
    }
}

/// Starts another server over `server`'s store, `seconds` later by its clock, and has it go on until it has nothing to do, before this returns, so that no other task of the runtime goes on meanwhile.
///
/// # Panics
///
/// Where the other server has something to do after many things.
fn goes_on_elsewhere(server: &Server, seconds: u64) {
    let other = server.again();
    other.move_to(after(other.now(), seconds));
    let (runner, task) = other.runner();
    let mut task = pin!(task.go_on());
    let mut idle = pin!(runner.idle());
    let rested = (0..50).any(|_| {
        assert_eq!(at_once(task.as_mut()), None);
        at_once(idle.as_mut()).is_some()
    });
    assert!(rested, "the other server has nothing to do");
}

/// A message that another server over the store took is answered unavailable, since what the machine made of it is not known where it was sent, and is taken once.
///
/// Scenario: a run waits, which the server's task does not hold; it is sent an order's message, and once that is recorded, and before the task goes on, another server starts over the store and goes on with the run until it has nothing to do. Then the same message is sent again.
///
/// Expected behavior:
/// - the first is answered unavailable, and the second `duplicate`;
/// - the record holds the message as admitted once, and the run has one refund.
#[test]
fn a_message_that_another_server_took_is_unavailable() {
    on_one_thread(async {
        let (server, runner, run) = not_held().await;
        let first = sent(&runner, &run, nudge("m1", "o1"));
        recorded(&server).await;
        goes_on_elsewhere(&server, 0);
        assert_eq!(first.await, Err(NotAnswered::Unavailable));
        let second = sent(&runner, &run, nudge("m1", "o1")).await;
        assert_eq!(second, Ok(MessageReply::Duplicate));
        let record = server.record(&run);
        let verdicts = [
            ("m1", MessageVerdict::Admitted),
            ("m1", MessageVerdict::Duplicate),
        ];
        assert_eq!(judged(&record), verdicts);
        assert_eq!(refunds(&record), 1);
    });
}

/// A message that another server took is answered unavailable also where a later one of the run is left for this server to take, which is answered what the machine made of it: neither waits for the run's end, which would answer `run_ended` of a message that was admitted.
///
/// Scenario: a run waits, which the server's task does not hold; it is sent two orders' messages, both on the task's queue, and once the first is recorded, and before the second is, another server starts over the store and goes on with the run until it has nothing to do.
///
/// Expected behavior:
/// - the first is answered unavailable, and the second `admitted`;
/// - the record holds both as admitted, in the order sent, and the run, which goes on, has two refunds.
#[test]
fn a_message_that_another_server_took_and_not_the_next_is_unavailable() {
    on_one_thread(async {
        let (server, runner, run) = not_held().await;
        let first = sent(&runner, &run, nudge("m1", "o1"));
        let second = sent(&runner, &run, nudge("m2", "o2"));
        recorded(&server).await;
        goes_on_elsewhere(&server, 0);
        assert_eq!(first.await, Err(NotAnswered::Unavailable));
        assert_eq!(second.await, Ok(MessageReply::Admitted));
        let record = server.record(&run);
        let verdicts = [
            ("m1", MessageVerdict::Admitted),
            ("m2", MessageVerdict::Admitted),
        ];
        assert_eq!(judged(&record), verdicts);
        assert_eq!(refunds(&record), 2);
        assert_eq!(record.run.status, Status::Running);
    });
}

/// A message that waits as another server ends its run is answered unavailable, and not `run_ended`, which says that nothing of it is kept: the other server may have taken it first.
///
/// Scenario: a run waits, which the server's task does not hold; it is sent a message for a receive that nothing follows, and once that is recorded, and before the task goes on, another server starts over the store a minute later, which takes the message, and then fires the timer of the run's wait, which ends the run. Then a second message is sent.
///
/// Expected behavior:
/// - the run completed, and its record holds the first message as admitted;
/// - the first is answered unavailable, and the second `run_ended`.
#[test]
fn a_message_of_a_run_that_another_server_ended_is_unavailable() {
    on_one_thread(async {
        let (server, runner, run) = not_held().await;
        let once = |id| message(id, "once", json!(1), "ada");
        let first = sent(&runner, &run, once("m1"));
        recorded(&server).await;
        goes_on_elsewhere(&server, 60);
        let record = server.record(&run);
        let completed = matches!(
            record.run.status,
            Status::Completed {
                output: _,
                ended_at: _
            }
        );
        assert!(completed, "{:?}", record.run.status);
        assert_eq!(judged(&record), [("m1", MessageVerdict::Admitted)]);
        assert_eq!(first.await, Err(NotAnswered::Unavailable));
        let second = sent(&runner, &run, once("m2")).await;
        assert_eq!(second, Ok(MessageReply::RunEnded));
    });
}
