// SPDX-License-Identifier: Apache-2.0
//! What a run's program answers a message with, and that it goes on after each (Temporal runner §3): an update that comes alone, one that comes once Temporal was asked to cancel the program, one whose argument cannot be read, and one whose sender leaves, once the program took it or before.

use kinegraph_runner::Runner;
use kinegraph_runner_temporal::{RECORD_WRITE, raw};
use kinegraph_runs::{MessageReply, MessageVerdict, RunId, Sender};
use log::Level;
use serde_json::{Value, json};
use temporalio_common::data_converters::RawValue;
use temporalio_common::protos::temporal::api::enums::v1::EventType;
use temporalio_common::protos::temporal::api::history::v1::HistoryEvent;
use temporalio_common::protos::temporal::api::history::v1::history_event::Attributes;

use super::{AN_HOUR, LIMIT, given, message, nudged, said_of_messages, sent, updates};
use crate::carried::mounted::{failures, places, seen};
use crate::driver::updated;
use crate::said::listen;
use crate::shop;
use crate::temporal::{Rig, carried, graphs};

/// A message that comes alone wakes the run's program, which makes its step and answers it in one task; it goes as the one argument of the update `kinegraph.message`, as the run's occurrence writes it, under an id that is not its own.
///
/// Scenario: a run that waits an hour is carried until its first step's write is answered and nothing of it is at work; the runner hands it the message `m1`, which the receive admits.
///
/// Expected behavior:
/// - the runner answers `admitted`;
/// - the program's history holds one update, whose argument is the message in its canonical form, and whose answer is `{"verdict":"admitted"}`;
/// - the update's id is not the message's;
/// - after the program's last task before it, the history holds one task and the update, so nothing else woke the program; and the write of the record that the message's step asked for stands before the next task;
/// - the record, once that write is made, holds the message as admitted, with who sent it, and the token of its receive.
///
/// It breaks where an update does not wake the program: the test then does not end within its limit.
#[test]
fn a_message_that_comes_alone_is_answered_once_its_step_is_made() {
    carried(LIMIT, |rig| async move {
        let document = nudged(&rig, AN_HOUR);
        let graphs = graphs();
        let body = async {
            let run = rig.start_of(&document, &json!({}), &graphs).await;
            let before = seen(&rig, &run, EventType::ActivityTaskCompleted, 2).await;
            let message = message("m1", &json!("o1"));
            let reply = rig.runner().message(&shop(), &run, message).await;
            assert_eq!(reply, Ok(MessageReply::Admitted));
            rig.store.made(3).await;
            (run, before.len())
        };
        let (run, before) = rig.serving(&graphs, Box::pin(body)).await;

        let history = rig.history(&run).await;
        let [update] = &updates(&history)[..] else {
            panic!("not one update: {history:?}");
        };
        let argument = r#"{"for":{"receive":"nudge"},"id":"m1","payload":{"order":"o1"},"sender":{"principal":"ana"}}"#;
        assert_eq!(update.argument, argument);
        assert_ne!(update.id, "m1");
        let (answered_at, answer) = update.answer.as_ref().unwrap();
        assert_eq!(*answer, Ok(json!({"verdict": "admitted"})));
        let task = [
            EventType::WorkflowTaskScheduled,
            EventType::WorkflowTaskStarted,
            EventType::WorkflowTaskCompleted,
        ];
        let came: Vec<EventType> = (history[before..update.taken_at].iter())
            .map(HistoryEvent::event_type)
            .collect();
        assert_eq!(came, task);
        let of_its_task: Vec<&str> = (history[update.taken_at..].iter())
            .take_while(|event| event.event_type() != EventType::WorkflowTaskScheduled)
            .filter_map(|event| match &event.attributes {
                Some(Attributes::ActivityTaskScheduledEventAttributes(activity)) => {
                    Some(activity.activity_type.as_ref().unwrap().name.as_str())
                }
                _ => None,
            })
            .collect();
        assert_eq!(of_its_task, [RECORD_WRITE]);
        let begun = places(&history[update.taken_at..*answered_at], task[1]);
        assert!(
            begun.is_empty(),
            "the answer came in a later task: {begun:?}"
        );

        let record = rig.record(&run).await;
        let taken: Vec<(&str, MessageVerdict, &Sender)> = (record.messages.iter())
            .map(|message| (message.id.0.as_str(), message.verdict, &message.sender))
            .collect();
        let ana = Sender::Principal("ana".to_owned());
        assert_eq!(taken, [("m1", MessageVerdict::Admitted, &ana)]);
        let asked: Vec<&Value> = (record.tokens.iter())
            .filter(|token| token.node.0 == "asked")
            .map(|token| &token.payload)
            .collect();
        assert_eq!(asked, [&json!({"order": "o1"})]);
    });
}

/// A message is answered though Temporal was asked to cancel the run's program, which changes nothing of a run.
///
/// Scenario: a run that waits an hour is carried until its first step's write is answered; Temporal is asked to cancel its program, and a task of the program's takes the request; the runner then hands the run the message `m1`.
///
/// Expected behavior:
/// - the runner answers `admitted`;
/// - no task of the program failed, and the run is open.
///
/// It breaks where the wait of an update for its answer ends by the request.
#[test]
fn a_message_is_answered_after_a_request_to_cancel_the_program() {
    carried(LIMIT, |rig| async move {
        let document = nudged(&rig, AN_HOUR);
        let graphs = graphs();
        let body = async {
            let run = rig.start_of(&document, &json!({}), &graphs).await;
            let _ = seen(&rig, &run, EventType::ActivityTaskCompleted, 2).await;
            rig.cancel(&run).await;
            let requested = EventType::WorkflowExecutionCancelRequested;
            let _ = seen(&rig, &run, requested, 1).await;
            let message = message("m1", &json!("o1"));
            let reply = rig.runner().message(&shop(), &run, message).await;
            assert_eq!(reply, Ok(MessageReply::Admitted));
            rig.store.made(3).await;
            run
        };
        let run = rig.serving(&graphs, Box::pin(body)).await;
        assert_eq!(failures(&rig.history(&run).await), []);
        assert!(!rig.record(&run).await.run.status.has_ended());
    });
}

/// An update whose argument cannot be read as a message is answered `null`, and changes nothing of the run: the server says so once, at `error`, with nothing of what it holds, and not again at a replay.
///
/// Scenario: a run that waits an hour is handed three updates `kinegraph.message`, whose arguments are a text, a message with no receive, and two values, each of which holds the word `unspoken`; the server's worker stops, and another carries the program on from its history and is handed the message `m1`.
///
/// Expected behavior:
/// - each of the three updates is answered `null`, and none fails;
/// - the server says one line of each, at `error`, with the space, the run and the update's name, and none holds `unspoken`; and none again once the second worker has carried the program on;
/// - `m1` is answered `admitted`, and the record holds that message alone;
/// - no task of the program failed.
///
/// It breaks where such an argument is taken as a message, and where it is what the program cannot take, as a fault of the run's: each of its tasks then fails.
#[test]
fn an_argument_that_cannot_be_read_is_answered_null_and_changes_nothing() {
    listen();
    carried(LIMIT, |rig| async move {
        let document = nudged(&rig, AN_HOUR);
        let graphs = graphs();
        let mut two = raw(&json!("unspoken")).unwrap();
        two.payloads
            .extend(given(&message("m0", &json!("o0"))).payloads);
        let unread: [RawValue; 3] = [
            raw(&json!("unspoken")).unwrap(),
            raw(&json!({"id": "unspoken", "payload": {"order": "o0"}, "sender": {"principal": "ana"}}))
                .unwrap(),
            two,
        ];
        let first = async {
            let run = rig.start_of(&document, &json!({}), &graphs).await;
            for (number, given) in unread.into_iter().enumerate() {
                let caller = sent(&rig, &run, &format!("u{number}"), given).await;
                assert_eq!(caller.await.unwrap(), Ok(Value::Null));
            }
            run
        };
        let run = rig.serving(&graphs, Box::pin(first)).await;
        let line = format!(
            "the run {} of the space shop takes nothing of an update `kinegraph.message`: it cannot be read",
            run.0
        );
        let said = vec![(Level::Error, line); 3];
        assert_eq!(said_of_messages(&run), said);

        let second = async {
            let message = message("m1", &json!("o1"));
            let reply = rig.runner().message(&shop(), &run, message).await;
            assert_eq!(reply, Ok(MessageReply::Admitted));
            rig.store.made(3).await;
        };
        rig.serving(&graphs, Box::pin(second)).await;
        assert_eq!(said_of_messages(&run), said);
        assert_eq!(failures(&rig.history(&run).await), []);
        let record = rig.record(&run).await;
        let taken: Vec<&str> = (record.messages.iter())
            .map(|message| message.id.0.as_str())
            .collect();
        assert_eq!(taken, ["m1"]);
    });
}

/// A message whose sender leaves once the program took its update, and before the program answers it, is taken all the same, its answer goes to nobody, and the run goes on to its end.
///
/// Scenario: the store does not serve the reading of a run's start, so that the run's program makes no step; a message is sent to the program, which takes its update, and the sender leaves; the store then serves the start, and the time of the run's wait of an hour is skipped once the message's write is made.
///
/// Expected behavior:
/// - as the sender leaves, the program's history holds the update, with no answer;
/// - the run completes, and its record holds the message, as admitted;
/// - the history holds that one update, answered `admitted`, and no task of the program failed.
///
/// It breaks where what the program took before its first step is dropped.
#[test]
fn a_message_whose_sender_leaves_once_the_program_took_it_is_admitted_and_the_run_goes_on() {
    carried(LIMIT, |rig| async move {
        let document = nudged(&rig, AN_HOUR);
        let graphs = graphs();
        rig.store.hold_starts();
        let body = async {
            let run = rig.start_of(&document, &json!({}), &graphs).await;
            let caller = sent(&rig, &run, "u1", given(&message("m1", &json!("o1")))).await;
            updated(&rig, &run).await;
            let taken = updates(&rig.history(&run).await);
            assert!(taken[0].answer.is_none(), "{taken:?}");
            caller.abort();
            rig.store.let_starts_go();
            rig.store.made(3).await;
            rig.skip_time(&run).await;
            rig.ended(&run).await;
            run
        };
        let run = rig.serving(&graphs, Box::pin(body)).await;
        assert_eq!(verdicts(&rig, &run).await, [admitted("m1")]);
        let history = rig.history(&run).await;
        let answers: Vec<Option<Result<Value, String>>> = (updates(&history).into_iter())
            .map(|update| update.answer.map(|(_, answer)| answer))
            .collect();
        assert_eq!(answers, [Some(Ok(json!({"verdict": "admitted"})))]);
        assert_eq!(failures(&history), []);
    });
}

/// A message whose sender left before a task of the program took it, and which is sent again with its id, counts once, and the run goes on to its end: whether Temporal kept the first sending is Temporal's, which holds an update in its memory alone until a task takes it.
///
/// Scenario: a run that waits an hour is carried until the program took the answer to its first step's write, and its worker stops; a message is sent to its program, and its sender leaves once Temporal holds it; a second worker, whose map of checked graphs is empty, so that the program's next task fails for a graph that its server does not hold, serves while the runner hands the run the same message; the time of the wait is skipped once a message's write is made.
///
/// Expected behavior:
/// - the second sending is answered `admitted`, or `duplicate` where the first was taken;
/// - the run completes, and its record holds the message as admitted once, and as nothing else but `duplicate`;
/// - a task of the program failed meanwhile, so the case is the one that it says.
///
/// It breaks where each sending counts as a message of its own.
#[test]
fn a_message_sent_again_after_its_sender_left_counts_once_and_the_run_goes_on() {
    carried(LIMIT, |rig| async move {
        let document = nudged(&rig, AN_HOUR);
        let first = graphs();
        let start = async {
            let run = rig.start_of(&document, &json!({}), &first).await;
            let _ = seen(&rig, &run, EventType::ActivityTaskCompleted, 2).await;
            run
        };
        let run = rig.serving(&first, Box::pin(start)).await;
        let m1 = message("m1", &json!("o1"));
        sent(&rig, &run, "u1", given(&m1)).await.abort();
        let second = async {
            let reply = rig.runner().message(&shop(), &run, m1).await;
            let counted = [Ok(MessageReply::Admitted), Ok(MessageReply::Duplicate)];
            assert!(counted.contains(&reply), "{reply:?}");
            rig.store.made(3).await;
            rig.skip_time(&run).await;
            rig.ended(&run).await;
        };
        rig.serving(&graphs(), Box::pin(second)).await;
        let (once, again) = verdicts(&rig, &run)
            .await
            .into_iter()
            .partition::<Vec<_>, _>(|(_, verdict)| *verdict == MessageVerdict::Admitted);
        assert_eq!(once, [admitted("m1")]);
        let duplicate = ("m1".to_owned(), MessageVerdict::Duplicate);
        assert!(again.iter().all(|taken| *taken == duplicate), "{again:?}");
        assert_ne!(failures(&rig.history(&run).await), []);
    });
}

/// Returns the id and the verdict of each message that the record of `run` holds, in their order.
async fn verdicts(rig: &Rig, run: &RunId) -> Vec<(String, MessageVerdict)> {
    let record = rig.record(run).await;
    (record.messages.into_iter())
        .map(|message| (message.id.0, message.verdict))
        .collect()
}

/// Returns what [`verdicts`] gives of the message `id` where it was admitted.
fn admitted(id: &str) -> (String, MessageVerdict) {
    (id.to_owned(), MessageVerdict::Admitted)
}
