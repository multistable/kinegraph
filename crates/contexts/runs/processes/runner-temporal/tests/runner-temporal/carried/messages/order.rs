// SPDX-License-Identifier: Apache-2.0
//! The place in which a run's program takes the messages of one task (Temporal runner §3): after the signals that came with them, each before the ends of the task's timers and activities, and each answered with what its own step made of it; and so again where another worker carries the program on from its history.

use std::time::Duration;

use graphs::Name;
use kinegraph_runner_temporal::RECORD_WRITE;
use kinegraph_runs::{MessageVerdict, RunId};
use machine::{job_key, root_tag};
use serde_json::{Value, json};
use temporalio_common::protos::temporal::api::enums::v1::EventType;

use super::{LIMIT, given, message, sent, until_handed, updates};
use crate::carried::mounted::author::EMISSION;
use crate::carried::mounted::started::said_to;
use crate::carried::mounted::{failures, manifest, places, seen};
use crate::kept_texts::kept;
use crate::limits::begins;
use crate::shop;
use crate::temporal::{Rig, carried, graphs};

/// The seconds of the wait whose timer ends while no worker serves.
const HOLD: u64 = 8;

/// Deploys to `shop` the workflow `crowded`, and returns its document: a start; after it the wait `hold` of [`HOLD`] seconds, and the mounted processes `first` and `kept`, whose work may each take 60; and the receive `asked`, named `nudge`, of messages that hold a text `order`, with a transform after it.
fn crowded(rig: &Rig) -> String {
    let pack = |id: &str| json!({"id": id, "kind": "shop.pack@1", "timeout_seconds": 60});
    let document = json!({
        "kinegraph": 1,
        "name": "crowded",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "hold", "kind": "wait@1", "with": {"duration_seconds": HOLD}},
            pack("first"),
            pack("kept"),
            {"id": "asked", "kind": "receive@1", "with": {
                "name": "nudge",
                "data_schema": {
                    "type": "object", "properties": {"order": {"type": "string"}}, "required": ["order"],
                },
            }},
            {"id": "noted", "kind": "transform@1", "with": {"value": 1}}
        ],
        "edges": [
            {"from": "start", "to": "hold"},
            {"from": "start", "to": "first"},
            {"from": "start", "to": "kept"},
            {"from": "asked", "to": "noted"}
        ],
        "output": {"done": true},
    })
    .to_string();
    let manifests = [manifest("shop")];
    let manifests: Vec<&str> = manifests.iter().map(String::as_str).collect();
    (rig.deployments).deploy(&shop(), &[kept("crowded", &document, &manifests)]);
    document
}

/// Returns the emission `id` on `packed` of the work of `node` in `run`.
fn emission(run: &RunId, node: &str, id: &str) -> Value {
    let job = job_key(run, &Name(node.to_owned()), &root_tag()).0;
    json!({"job": job, "id": id, "port": "packed", "payload": {"parcel": 1}})
}

/// Two messages that come in one task of Temporal's with a signal, a timer's end and the answer to a write of the record are taken after the signal and before the timer's end, each answered with its own verdict; nothing that came is lost; and another worker, which carries the program on from its history, takes them so again and answers neither anew.
///
/// Scenario: a run of a wait of 8 seconds and of two mounted processes is carried until Temporal has said that the program of each started and has the answer to its first step's write, which is held back from the program until it is handed a message, and its worker stops. Once the wait's timer has ended, with no worker there, the run's program is signalled that `first` emitted, and sent, each once Temporal holds the one before, `m1`, which the receive admits, and `m2`, whose order is no text. A second worker takes the program up from its history until both are answered, and the write of each of its four steps is, and stops; a third takes it up again, and the program is signalled that `kept` emitted, by which the run ends.
///
/// Expected behavior:
/// - the history holds the timer's end, the signal and both messages with one task begun before them, so they came in one task; where they did not, the test fails, and says so, since it then holds nothing;
/// - the sender of `m1` is answered `admitted`, and that of `m2` `violated`, with what was expected and what was found; and the history holds one answer of each;
/// - the run's record holds the token of `first`, then that of the message, then that of the wait, and the two messages with their verdicts, in their order;
/// - the run completes and its program ends, so the answers to the writes were each taken, and no task of it failed.
///
/// It breaks where a message is taken after the end of a timer of its task, or before a signal that came first; where one alone is taken as the program is woken; where the answers of two are swapped; and where an answer loses what was expected.
#[test]
fn the_messages_of_a_task_are_taken_in_their_place_and_each_gets_its_own_answer() {
    carried(LIMIT, |mut rig| async move {
        rig.interceptor = Some(until_handed(1, RECORD_WRITE));
        let document = crowded(&rig);
        let graphs = graphs();
        let first = async {
            let run = rig.start_of(&document, &json!({}), &graphs).await;
            let _ = seen(&rig, &run, EventType::ChildWorkflowExecutionStarted, 2).await;
            let _ = seen(&rig, &run, EventType::ActivityTaskCompleted, 2).await;
            run
        };
        let run = rig.serving(&graphs, Box::pin(first)).await;
        fired(&rig, &run).await;
        said_to(&rig, &run, EMISSION, &emission(&run, "first", "e1")).await;
        let admitted = message("m1", &json!("o1"));
        let admitted = sent(&rig, &run, "u1", given(&admitted)).await;
        let violated = message("m2", &json!(7));
        let violated = sent(&rig, &run, "u2", given(&violated)).await;
        let second = async {
            begins("the answers of the two messages");
            let answers = (admitted.await.unwrap(), violated.await.unwrap());
            let _ = seen(&rig, &run, EventType::ActivityTaskCompleted, 6).await;
            answers
        };
        let (admitted, violated) = rig.serving(&graphs, Box::pin(second)).await;
        let third = async {
            said_to(&rig, &run, EMISSION, &emission(&run, "kept", "e2")).await;
            rig.ended(&run).await;
        };
        rig.serving(&graphs, Box::pin(third)).await;

        let history = rig.history(&run).await;
        let updates = updates(&history);
        let taken: Vec<&str> = updates.iter().map(|update| update.id.as_str()).collect();
        assert_eq!(taken, ["u1", "u2"]);
        let came = &history[places(&history, EventType::TimerFired)[0]..updates[1].taken_at];
        let begun = places(came, EventType::WorkflowTaskStarted);
        let signaled = places(came, EventType::WorkflowExecutionSignaled);
        assert!(
            begun.len() == 1 && signaled.len() == 1 && signaled[0] < begun[0],
            "the signal and the messages did not come in the task of the timer's end, and the test holds nothing of their order: {begun:?} {signaled:?}"
        );
        assert_eq!(failures(&history), []);

        assert_eq!(admitted, Ok(json!({"verdict": "admitted"})));
        let violation = json!({"at": "/order", "expected": "text", "found": "number"});
        assert_eq!(
            violated,
            Ok(json!({"verdict": "violated", "violation": violation}))
        );
        let answers: Vec<Result<Value, String>> = (updates.into_iter())
            .map(|update| update.answer.unwrap().1)
            .collect();
        assert_eq!(answers, [admitted, violated]);

        let record = rig.record(&run).await;
        let made: Vec<&str> = (record.tokens.iter())
            .map(|token| token.node.0.as_str())
            .filter(|node| ["first", "asked", "hold", "kept"].contains(node))
            .collect();
        assert_eq!(made, ["first", "asked", "hold", "kept"]);
        let verdicts: Vec<(&str, MessageVerdict)> = (record.messages.iter())
            .map(|message| (message.id.0.as_str(), message.verdict))
            .collect();
        let expected = [
            ("m1", MessageVerdict::Admitted),
            ("m2", MessageVerdict::Violated),
        ];
        assert_eq!(verdicts, expected);
        assert!(record.run.status.has_ended());
    });
}

/// Waits until the history of the program of `run` holds the end of a timer, whether a worker serves or not.
async fn fired(rig: &Rig, run: &RunId) {
    begins("the wait for the end of a timer");
    while places(&rig.history(run).await, EventType::TimerFired).is_empty() {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}
