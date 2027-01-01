// SPDX-License-Identifier: Apache-2.0
//! A message beside what else the task has to do: other messages of the run and of another, of which each sender is answered its own; the run's own first step, where the store did not serve it; the limit and the timer of the message's instant, which go first; an attempt at work; a held `read`, which the message's step ends; and another run's settlement, which many messages hold up no more than one call would.

use std::num::NonZeroU64;
use std::pin::pin;

use at_once::at_once;
use futures_util::future::join4;
use kept_live_runs::NotStepped;
use runs::record::Status;
use runs::{MessageReply, MessageVerdict, Read, SettleReply};
use serde_json::{Value, json};
use starting::read;

use super::{asking, judged, message, nudge, refunded, refunds, sent, server};
use crate::driver::handed;
use crate::kept::Store;
use crate::limits::after;
use crate::plants::{Method, Plant};
use crate::{on_one_thread, shop};

/// Each sender is answered for its own message, of messages of one run and of two that are on the queue at once.
///
/// Scenario: two runs wait; the one is sent an order's message, the other a message for no receive, and the one then the same id again and one for no receive, all before the runner's task goes on, each awaited by its own sender.
///
/// Expected behavior:
/// - the senders are answered `admitted`, `no_receive`, `duplicate` and `no_receive`, each its own message's verdict;
/// - the records of the two runs hold three messages and one, in the order sent.
#[test]
fn each_sender_is_answered_for_its_own_message() {
    let server = server(Store::default());
    on_one_thread(async {
        let (runner, _task) = server.going();
        let one = server.start(&runner, &asking()).await;
        let other = server.start(&runner, &asking()).await;
        let _ = runner.idle().await.unwrap();
        let nobody = |id| message(id, "nobody", json!(1), "ada");
        let answers = join4(
            sent(&runner, &one, nudge("m1", "o1")),
            sent(&runner, &other, nobody("n1")),
            sent(&runner, &one, nudge("m1", "o1")),
            sent(&runner, &one, nobody("n2")),
        )
        .await;
        assert_eq!(
            answers,
            (
                Ok(MessageReply::Admitted),
                Ok(MessageReply::NoReceive),
                Ok(MessageReply::Duplicate),
                Ok(MessageReply::NoReceive),
            )
        );
        assert_eq!(
            judged(&server.record(&one)),
            [
                ("m1", MessageVerdict::Admitted),
                ("m1", MessageVerdict::Duplicate),
                ("n2", MessageVerdict::NoReceive),
            ]
        );
        assert_eq!(
            judged(&server.record(&other)),
            [("n1", MessageVerdict::NoReceive)]
        );
    });
}

/// A message of a run whose first step the store did not serve is taken once the store serves the run again, after the start's `started`.
///
/// Scenario: a run is started, and the store does not serve its first step, so that none of it is made; the store serves each call after that one, and the run is sent an order's message, with the clock where it stood.
///
/// Expected behavior:
/// - the message is answered `admitted`;
/// - the store kept the message, then the step that takes the start's `started`, occurrence 1, and then the one that takes the message, occurrence 2.
#[test]
fn a_message_before_the_first_step_of_its_run_is_taken_after_it() {
    let server = server(Store::default());
    let unserved = Plant::Stepped(NotStepped::Unavailable);
    server.store.plant(Method::Step, 1, unserved);
    on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &asking()).await;
        let _ = runner.idle().await.unwrap();
        assert_eq!(server.store.calls(Method::Step), 1);
        assert_eq!(server.store.written(), []);
        let answer = sent(&runner, &run, nudge("m1", "o1")).await;
        assert_eq!(answer, Ok(MessageReply::Admitted));
        let kept: Vec<_> = (server.store.written().iter())
            .map(|written| (written.method, written.taken.map(NonZeroU64::get)))
            .collect();
        assert_eq!(
            kept,
            [
                (Method::RecordMessage, None),
                (Method::Step, Some(1)),
                (Method::Step, Some(2)),
            ]
        );
    });
}

/// A limit and a timer that came at the instant of a message go before it, as they go before a `settle` of that instant.
///
/// Scenario: a run waits a minute of itself and for nothing else, and the clock is moved to the end of that minute, where a message is sent before the runner's task goes on. Apart, such a run is sent a message a second after its start, whose refund no worker takes for its 300 seconds; the clock is moved past the run's wait, and then to the end of those 300 seconds, where a second message is sent before the task goes on; and, apart again, a message is sent a second before the minute's end.
///
/// Expected behavior:
/// - the message at the timer's instant is answered `run_ended`, as the firing ended the run, which completed;
/// - so is the one at the limit's instant, as the refund failed there, `attempt.no_worker`, and the run with it;
/// - the one a second before is answered `admitted`.
#[test]
fn what_came_at_the_instant_of_a_message_goes_before_it() {
    let at_the_timer = server(Store::default());
    let at_the_limit = server(Store::default());
    let before = server(Store::default());
    on_one_thread(async {
        let (runner, _task) = at_the_timer.going();
        let run = at_the_timer.start(&runner, &asking()).await;
        let _ = runner.idle().await.unwrap();
        at_the_timer.move_to(after(at_the_timer.now(), 60));
        let late = sent(&runner, &run, nudge("m1", "o1")).await;
        assert_eq!(late, Ok(MessageReply::RunEnded));
        let status = at_the_timer.record(&run).run.status;
        assert!(
            matches!(
                status,
                Status::Completed {
                    output: _,
                    ended_at: _
                }
            ),
            "{status:?}"
        );

        let (runner, _task) = at_the_limit.going();
        let run = at_the_limit.start(&runner, &asking()).await;
        let _ = runner.idle().await.unwrap();
        let sent_at = after(at_the_limit.now(), 1);
        at_the_limit.move_to(sent_at);
        let first = sent(&runner, &run, nudge("m1", "o1")).await;
        assert_eq!(first, Ok(MessageReply::Admitted));
        at_the_limit.move_to(after(sent_at, 299));
        let _ = runner.idle().await.unwrap();
        assert_eq!(at_the_limit.record(&run).run.status, Status::Running);
        at_the_limit.move_to(after(sent_at, 300));
        let late = sent(&runner, &run, nudge("m2", "o2")).await;
        assert_eq!(late, Ok(MessageReply::RunEnded));
        let status = at_the_limit.record(&run).run.status;
        assert!(
            matches!(
                status,
                Status::Failed {
                    error: _,
                    ended_at: _
                }
            ),
            "{status:?}"
        );

        let (runner, _task) = before.going();
        let run = before.start(&runner, &asking()).await;
        let _ = runner.idle().await.unwrap();
        before.move_to(after(before.now(), 59));
        let early = sent(&runner, &run, nudge("m1", "o1")).await;
        assert_eq!(early, Ok(MessageReply::Admitted));
    });
}

/// A run takes a message while an effect of it is at work, and goes on with both: the attempt is settled after as if none had come.
///
/// Scenario: a run is sent an order's message, whose refund a worker is handed; while the worker has it, the run is sent a second order's; the worker settles the first refund, and is handed the second and settles it; then the run's wait ends.
///
/// Expected behavior:
/// - both messages are answered `admitted`, and both settles `accepted`;
/// - the run has completed, with two refunds.
#[test]
fn a_run_takes_a_message_while_an_effect_of_it_is_at_work() {
    let server = server(Store::default());
    on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &asking()).await;
        let _ = runner.idle().await.unwrap();
        let mut jobs = Vec::new();
        for (id, order) in [("m1", "o1"), ("m2", "o2")] {
            let answer = sent(&runner, &run, nudge(id, order)).await;
            assert_eq!(answer, Ok(MessageReply::Admitted), "{id}");
            if id == "m1" {
                jobs.extend(handed(&runner).await);
            }
        }
        for _ in 0..2 {
            let job = jobs.remove(0);
            assert_eq!(refunded(&runner, &job).await, Ok(SettleReply::Accepted));
            jobs.extend(handed(&runner).await);
        }
        server.move_to(after(server.now(), 60));
        let _ = runner.idle().await.unwrap();
        let record = server.record(&run);
        assert!(
            matches!(
                record.run.status,
                Status::Completed {
                    output: _,
                    ended_at: _
                }
            ),
            "{:?}",
            record.run.status
        );
        assert_eq!(refunds(&record), 2);
    });
}

/// A held `read` of a run is answered once the step that takes a message is kept, with the record that holds the message.
///
/// Scenario: a run waits; a `read` of its record after its number, held for a minute, is asked; then the run is sent a message for no receive, which starts nothing.
///
/// Expected behavior:
/// - the `read` is held until the message's step, and is answered, with the clock where it stood, once the message is;
/// - its record is the one at the next number, which holds the message.
#[test]
fn a_held_read_is_answered_at_the_step_of_a_message() {
    let server = server(Store::default());
    on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &asking()).await;
        let _ = runner.idle().await.unwrap();
        let number = server.record(&run).number.get();
        let body: Read =
            serde_json::from_value(json!({"run": run, "after": number, "wait_seconds": 60}))
                .unwrap();
        let space = shop();
        let mut held = pin!(read(
            &*server.store,
            &server.waiters,
            &*server.clock,
            &space,
            &body
        ));
        assert!(at_once(held.as_mut()).is_none());
        let refused = sent(&runner, &run, message("m1", "nobody", json!(1), "ada")).await;
        assert_eq!(refused, Ok(MessageReply::NoReceive));
        let text = at_once(held.as_mut()).unwrap().unwrap();
        let answered: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(answered["number"], json!(number + 1));
        assert_eq!(answered["messages"][0]["id"], json!("m1"));
    });
}

/// How many messages [`many_messages_hold_up_another_run_as_one_call_would`] sends the one run.
const MANY: usize = 50;

/// Many messages of one run hold up another run no more than as many other calls would: each is one record as its turn on the queue comes, and the run's steps, one for each, are made one at a time, between what else is asked.
///
/// Scenario: two runs wait, the second with a refund that a worker was handed; the first is sent 50 messages for no receive, and then the worker settles the second's refund, all before the runner's task goes on.
///
/// Expected behavior:
/// - every message is answered `no_receive` and the settle `accepted`;
/// - the store keeps the 50 messages, then the settlement, with at most one step of the first run between them; and then the second run's step, with at most two steps of the first before it.
#[test]
fn many_messages_hold_up_another_run_as_one_call_would() {
    let server = server(Store::default());
    on_one_thread(async {
        let (runner, _task) = server.going();
        let many = server.start(&runner, &asking()).await;
        let other = server.start(&runner, &asking()).await;
        let _ = runner.idle().await.unwrap();
        let first = sent(&runner, &other, nudge("m1", "o1")).await;
        assert_eq!(first, Ok(MessageReply::Admitted));
        let job = handed(&runner).await.remove(0);
        let before = server.store.written().len();

        let messages: Vec<_> = (0..MANY)
            .map(|at| {
                let message = message(&format!("m{at}"), "nobody", json!(at), "ada");
                sent(&runner, &many, message)
            })
            .collect();
        assert_eq!(refunded(&runner, &job).await, Ok(SettleReply::Accepted));
        for answer in messages {
            assert_eq!(answer.await, Ok(MessageReply::NoReceive));
        }
        let _ = runner.idle().await.unwrap();

        let written = server.store.written().split_off(before);
        let steps_of_the_many_before = |method, run| {
            let at = (written.iter())
                .position(|written| written.method == method && written.run == run)
                .unwrap();
            let recorded = (written[..at].iter())
                .filter(|written| written.method == Method::RecordMessage)
                .count();
            (recorded, at - recorded)
        };
        let (recorded, steps) = steps_of_the_many_before(Method::RecordSettled, other.clone());
        assert_eq!(recorded, MANY);
        assert!(steps <= 1, "{steps} steps before the settlement");
        let (_, before) = steps_of_the_many_before(Method::Step, other.clone());
        // The settlement's own record is one of them.
        assert!(before <= 3, "{before} writes before the other run's step");
    });
}
