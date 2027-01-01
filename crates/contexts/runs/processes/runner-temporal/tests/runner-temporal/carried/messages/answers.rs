// SPDX-License-Identifier: Apache-2.0
//! What a run's program answers a message with, and that it goes on after each (Temporal runner §3): an update that comes alone, one that comes once Temporal was asked to cancel the program, one whose argument cannot be read, and one whose sender went away.

use kinegraph_runner::Runner;
use kinegraph_runner_temporal::{RECORD_WRITE, raw};
use kinegraph_runs::{MessageReply, MessageVerdict, Sender};
use log::Level;
use serde_json::{Value, json};
use temporalio_common::data_converters::RawValue;
use temporalio_common::protos::temporal::api::enums::v1::EventType;
use temporalio_common::protos::temporal::api::history::v1::HistoryEvent;
use temporalio_common::protos::temporal::api::history::v1::history_event::Attributes;

use super::{AN_HOUR, LIMIT, given, message, nudged, said_of_messages, sent, updates};
use crate::carried::mounted::{failures, places, seen};
use crate::said::listen;
use crate::shop;
use crate::temporal::{carried, graphs};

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

/// An update whose argument cannot be read as a message fails, and changes nothing of the run: the server says so once, at `error`, with nothing of what it holds, and not again at a replay.
///
/// Scenario: a run that waits an hour is handed three updates `kinegraph.message`, whose arguments are a text, a message with no receive, and two values, each of which holds the word `unspoken`; the server's worker stops, and another carries the program on from its history and is handed the message `m1`.
///
/// Expected behavior:
/// - each of the three updates fails, with the message that the message cannot be read;
/// - the server says one line of each, at `error`, with the space, the run and the update's name, and none holds `unspoken`; and none again once the second worker has carried the program on;
/// - `m1` is answered `admitted`, and the record holds that message alone;
/// - no task of the program failed.
///
/// It breaks where such an argument is taken as a message, and where it is what the program cannot take, as a fault of the run's: each of its tasks then fails.
#[test]
fn an_argument_that_cannot_be_read_fails_its_update_and_changes_nothing() {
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
                let failed = caller.await.unwrap();
                assert_eq!(failed, Err("the message cannot be read".to_owned()));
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

/// A message whose sender went away before the program took it is taken all the same, its answer goes to nobody, and the run goes on to its end; though the program's task failed once meanwhile, for a graph that its server did not hold.
///
/// Scenario: a run that waits an hour is carried until its first step's write is made, and its worker stops; a message is sent to its program, and its sender goes away once Temporal holds it; a second worker, whose map of checked graphs is empty, serves, and time is skipped once the message's write is made.
///
/// Expected behavior:
/// - the run completes, and its record holds the message as admitted;
/// - the program's history holds one update, with its answer.
///
/// It breaks where the program waits for a sender that is gone, and where a message of a task that failed is lost with it.
#[test]
fn a_message_whose_sender_went_away_is_taken_and_the_run_goes_on() {
    carried(LIMIT, |rig| async move {
        let document = nudged(&rig, AN_HOUR);
        let first = graphs();
        let start = async {
            let run = rig.start_of(&document, &json!({}), &first).await;
            rig.store.made(2).await;
            run
        };
        let run = rig.serving(&first, Box::pin(start)).await;
        let message = given(&message("m1", &json!("o1")));
        sent(&rig, &run, "u1", message).await.abort();
        let second = async {
            rig.store.made(3).await;
            rig.skip_time(&run).await;
            rig.ended(&run).await;
        };
        rig.serving(&graphs(), Box::pin(second)).await;
        let record = rig.record(&run).await;
        let taken: Vec<(&str, MessageVerdict)> = (record.messages.iter())
            .map(|message| (message.id.0.as_str(), message.verdict))
            .collect();
        assert_eq!(taken, [("m1", MessageVerdict::Admitted)]);
        let history = rig.history(&run).await;
        let answers: Vec<Option<Result<Value, String>>> = (updates(&history).into_iter())
            .map(|update| update.answer.map(|(_, answer)| answer))
            .collect();
        assert_eq!(answers, [Some(Ok(json!({"verdict": "admitted"})))]);
    });
}
