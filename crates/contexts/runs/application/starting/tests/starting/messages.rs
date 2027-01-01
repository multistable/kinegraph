// SPDX-License-Identifier: Apache-2.0
//! `message` hands a live run's message to the runner and gives its answer, and answers with the runner not asked a run that is not in the space, one that has ended, and a payload past a value's bound, of which nothing is kept (API §7.1, foundations §2.5, bounds §1).

use access::Space;
use at_once::at_once;
use graphs::Name;
use kept_runs::{KeptRuns as _, NotRead};
use kinegraph_runner::NotAnswered;
use kinegraph_runs::record::{Record, RecordWrite, Status};
use kinegraph_runs::{
    ArrivalId, Edition, Found, Message, MessageFor, MessageReply, Pointer, RunId, Sender,
    VALUE_DEEPEST, VALUE_MOST_BYTES, Violation,
};
use kinegraph_starting::{CheckedGraphs, NotReplied};
use log::Level;
use serde_json::{Value, json};

use crate::kept_texts::{document, kept};
use crate::planted::{DeploymentsFault, RunsFault};
use crate::said::{listen, said_with};
use crate::{AT, PRINCIPAL, Server, instant, shop};

/// Returns a server whose space `shop` has `orders` live with a receive `payment` beside its start and its transform, and a run of it.
fn receiving() -> (Server, RunId) {
    let server = Server::default();
    let mut orders = document("orders", &json!(1));
    let nodes = orders["nodes"].as_array_mut().unwrap();
    nodes.push(json!({"id": "paid", "kind": "receive@1", "with": {"name": "payment"}}));
    server
        .deployments
        .deploy(&shop(), &[kept("orders", &orders.to_string(), &[])]);
    let run = server.started();
    (server, run)
}

/// Returns the body of a message `m-1` to `run` for the receive `receive`, which carries `payload`.
fn body(run: &RunId, receive: &str, payload: &Value) -> Value {
    json!({"run": run, "id": "m-1", "receive": receive, "payload": payload})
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

/// Returns a list that nests `depth` deep.
fn nesting(depth: usize) -> Value {
    (1..depth).fold(json!([]), |inner, _| json!([inner]))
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
    let (server, run) = receiving();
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
        let answered = server.message(&shop(), body(&run, "payment", &payload));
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
/// Scenario: `orders` is started in `shop`, and its run is written as cancelled; the runner is told to answer `admitted`; a message for `payment` is sent, and one whose payload is past a value's bound.
///
/// Expected behavior:
/// - each is answered `run_ended`;
/// - the runner was handed no message, and no revision was read after the start's.
#[test]
fn a_message_for_a_run_that_has_ended_is_answered_with_the_runner_not_asked() {
    let (server, run) = receiving();
    cancelled(&server, &run);
    server.runner.replies(Ok(MessageReply::Admitted));
    let read_before = server.deployments.calls.of("revisions");

    for payload in [json!({"cents": 5}), nesting(VALUE_DEEPEST + 1)] {
        assert_eq!(
            server.message(&shop(), body(&run, "payment", &payload)),
            Ok(MessageReply::RunEnded)
        );
    }

    assert_eq!(server.runner.messages(), []);
    assert_eq!(server.deployments.calls.of("revisions"), read_before);
}

/// A message for a run that is not kept in the space is not found, and the runner is not asked: a run of another space is answered as one that no start made, whether it is live or has ended.
///
/// Scenario: two runs of `orders` are started in `shop`, one is written as cancelled, and the runner is told to answer `admitted`; a message is sent in `shop` to an id that no start made, and in `depot` to each run, each twice: with a payload within a value's bound, and with one past it.
///
/// Expected behavior:
/// - each is `NotFound`, whatever its payload;
/// - the runner was handed no message.
#[test]
fn a_message_for_a_run_not_kept_in_the_space_is_not_found() {
    let (server, live) = receiving();
    let ended = server.started();
    cancelled(&server, &ended);
    server.runner.replies(Ok(MessageReply::Admitted));
    let depot: Space = "depot".parse().unwrap();
    let unknown = RunId("01a29d16-16ba-7dd3-bce3-196a4c5ea485".to_owned());

    for (space, run) in [(shop(), &unknown), (depot.clone(), &live), (depot, &ended)] {
        for payload in [json!(null), nesting(VALUE_DEEPEST + 1)] {
            assert_eq!(
                server.message(&space, body(run, "payment", &payload)),
                Err(NotReplied::NotFound),
                "{run:?}"
            );
        }
    }

    assert_eq!(server.runner.messages(), []);
}

/// A payload past a value's bound is handed to no runner, so nothing of it is kept, and is answered by the first verdict that applies: `no_receive` where the run's revision has no receive of the name, and else `violated`, with the violation of the whole value (bounds §1). One at the bound is handed over.
///
/// Scenario: `orders` is started in `shop`, and the runner is told to answer `admitted`; messages are sent for `payment` and for `refund`, which `orders` does not have, that carry a list nesting one level past the bound, and a text one byte past it in its canonical form; then two for `payment` that carry a list and a text at the bound.
///
/// Expected behavior:
/// - for `payment`, each past the bound is `violated`, at the root, with the bound as what was expected and the kind of value that was found;
/// - for `refund`, each is `no_receive`;
/// - each at the bound is `admitted`, and the two are all that the runner was handed.
#[test]
fn a_payload_past_a_value_s_bound_is_answered_and_handed_to_no_runner() {
    let (server, run) = receiving();
    server.runner.replies(Ok(MessageReply::Admitted));
    let text = |bytes: usize| json!("a".repeat(bytes - 2));
    let past = [
        (
            nesting(VALUE_DEEPEST + 1),
            format!("a value that nests no deeper than {VALUE_DEEPEST}"),
            Found::Array,
        ),
        (
            text(VALUE_MOST_BYTES + 1),
            format!("a value of at most {VALUE_MOST_BYTES} bytes, written in its canonical form"),
            Found::String,
        ),
    ];

    for (payload, expected, found) in past {
        let violation = Violation {
            at: Pointer::root(),
            expected,
            found,
        };
        assert_eq!(
            server.message(&shop(), body(&run, "payment", &payload)),
            Ok(MessageReply::Violated { violation })
        );
        assert_eq!(
            server.message(&shop(), body(&run, "refund", &payload)),
            Ok(MessageReply::NoReceive)
        );
    }
    assert_eq!(server.runner.messages(), []);

    let at = [nesting(VALUE_DEEPEST), text(VALUE_MOST_BYTES)];
    for payload in &at {
        assert_eq!(
            server.message(&shop(), body(&run, "payment", payload)),
            Ok(MessageReply::Admitted)
        );
    }
    let handed = server.runner.messages();
    let carried: Vec<&Value> = (handed.iter())
        .map(|(_, _, message)| &message.payload)
        .collect();
    assert_eq!(carried, at.each_ref());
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
        let (server, run) = receiving();
        server.runner.replies(Ok(MessageReply::Admitted));
        server.runs.plant(fault);
        assert_eq!(
            server.message(&shop(), body(&run, "payment", &json!(1))),
            Err(answered),
            "{fault:?}"
        );
        assert_eq!(server.runner.messages(), [], "{fault:?}");
    }
    let (server, run) = receiving();
    for (not_answered, answered) in [
        (NotAnswered::Unavailable, NotReplied::Unavailable),
        (NotAnswered::Unreadable, NotReplied::Unreadable),
    ] {
        server.runner.replies(Err(not_answered));
        assert_eq!(
            server.message(&shop(), body(&run, "payment", &json!(1))),
            Err(answered)
        );
    }
    assert_eq!(server.runner.messages().len(), 2);
}

/// A payload past a value's bound whose run's graph is not given is answered no verdict, and one line says why, with nothing of the message.
///
/// Scenario: `orders` is started in `shop`, and the server's map of checked graphs is then an empty one; a message whose payload nests past the bound is sent while what keeps the deployments does not serve a revision's texts, and while it gives a document back as no JSON.
///
/// Expected behavior:
/// - the first is `Unavailable`, and the second `Unreadable`;
/// - each says one line at `warn` that names the run and the space, and neither the message's id nor the receive.
#[test]
fn a_payload_past_the_bound_whose_graph_is_not_given_is_answered_no_verdict() {
    listen();
    for (fault, answered) in [
        (
            DeploymentsFault::RevisionsUnavailable,
            NotReplied::Unavailable,
        ),
        (DeploymentsFault::NotJson, NotReplied::Unreadable),
    ] {
        let (mut server, run) = receiving();
        server.graphs = CheckedGraphs::default();
        server.deployments.plant(fault);

        let answer = server.message(&shop(), body(&run, "payment", &nesting(VALUE_DEEPEST + 1)));

        assert_eq!(answer, Err(answered), "{fault:?}");
        let lines = said_with(&run.0);
        assert_eq!(lines.len(), 1, "{lines:?}");
        let (level, line) = &lines[0];
        assert_eq!(*level, Level::Warn);
        assert!(line.contains("of the space shop"), "{line}");
        assert!(!line.contains("m-1") && !line.contains("payment"), "{line}");
    }
}
