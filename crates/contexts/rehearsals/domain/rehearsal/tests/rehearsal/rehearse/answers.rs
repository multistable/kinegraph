// SPDX-License-Identifier: Apache-2.0
//! What a rehearsal answers in place of a node's work (scenario §2, §4, §6): a stand-in's answer by the attempt's number, an error that the engine makes, the kind's first example, and a node with neither, at which the rehearsal stops; what the work of a mounted process emits is [`super::mounted`]'s; and the order in which what is owed is due.

use kinegraph_rehearsals::Rehearsed;
use serde_json::{Value, json};

use super::aids::{START, attempts, crashed, made, record_of, rehearsed, tokens};

/// Each attempt is answered from the node's stand-in by its number, an attempt past the list's end by its last, and every attempt by a stand-in that is one answer, at the instant from which it may start, so a wait before another attempt passes on the held clock; and the record hands out no job: an attempt names no worker, has no `handed_out_at`, and ends at its `ready_at` (scenario §2, §4, §6).
///
/// Scenario: `thin` is rehearsed with 500 cents, so `refund` is asked for, whose retry makes 3 attempts with a first wait of 1.5 seconds that doubles: once with the stand-in `shop.busy`, that another attempt could help, then an output; once with `shop.refused`, saying the same, then `shop.busy`; and once with the stand-in `shop.busy` as one answer, and not a list.
///
/// Expected behavior:
/// - the first run completes after two attempts, which ended at its start and 1.5 seconds later, the first `shop.busy` and the second with no failure;
/// - the second run fails after three attempts, `shop.refused`, `shop.busy` and `shop.busy`, which ended at its start, 1.5 seconds later and 4.5 seconds later;
/// - the third run fails after three attempts, each `shop.busy`, which ended at the same instants;
/// - in each, every attempt is ready at the instant at which it ended, and names no worker and no `handed_out_at`.
#[test]
fn an_attempt_is_answered_by_its_number_and_past_the_list_by_its_last() {
    for (name, status, ended, failed) in [
        (
            "busy, then an output",
            "completed",
            vec![START, "2000-01-01T00:00:01.5Z"],
            vec![json!("shop.busy"), Value::Null],
        ),
        (
            "refused, then busy",
            "failed",
            vec![START, "2000-01-01T00:00:01.5Z", "2000-01-01T00:00:04.5Z"],
            vec![
                json!("shop.refused"),
                json!("shop.busy"),
                json!("shop.busy"),
            ],
        ),
        (
            "busy, one answer",
            "failed",
            vec![START, "2000-01-01T00:00:01.5Z", "2000-01-01T00:00:04.5Z"],
            vec![json!("shop.busy"); 3],
        ),
    ] {
        let record = record_of(&rehearsed(name).unwrap());
        assert_eq!(record["run"]["status"], status, "{name}");
        let attempts = attempts(&record, "refund");
        let read = |field: &str, inner: Option<&str>| {
            (attempts.iter())
                .map(|attempt| {
                    inner.map_or_else(
                        || attempt[field].clone(),
                        |inner| attempt[field][inner].clone(),
                    )
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            read("ended_at", None),
            ended.into_iter().map(Value::from).collect::<Vec<_>>()
        );
        assert_eq!(read("failure", Some("type")), failed, "{name}");
        assert_eq!(read("ready_at", None), read("ended_at", None), "{name}");
        for absent in ["worker", "handed_out_at"] {
            assert_eq!(
                read(absent, None),
                vec![Value::Null; attempts.len()],
                "{name}"
            );
        }
    }
}

/// An `error` of a type with which the engine fails an attempt settles the attempt as a failure that the engine made, which the machine takes as it stands, and never as one that a worker gave, which the machine would judge (scenario §2, machine §2).
///
/// Scenario: `thin` is rehearsed with 500 cents and `refund`'s stand-in `failure.violated`, whose details are a violation, saying that no other attempt could help. A worker's `failure.violated` names a type that the kind does not state, so the machine would fail its attempt with a `failure.violated` of its own that describes it.
///
/// Expected behavior:
/// - the run fails after one attempt, whose failure is the stand-in's, as it stands.
#[test]
fn an_error_that_the_engine_makes_is_taken_as_it_stands() {
    let record = record_of(&rehearsed("an error that the engine makes").unwrap());
    assert_eq!(record["run"]["status"], "failed");
    let attempts = attempts(&record, "refund");
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0]["failure"], made());
}

/// An `error` of a type of the engine's that a worker gives, and with which the engine fails no attempt, settles the attempt as a failure that a worker gave, so the rehearsal goes on as the run does, and is no fault of the program (scenario §2, errors §4).
///
/// Scenario: `thin` is rehearsed with 500 cents and `refund`'s stand-in `attempt.crashed`, which a worker's library gives where the kind's code ended in an error that it did not give as a failure, saying that no other attempt could help.
///
/// Expected behavior:
/// - the run fails after one attempt, whose failure is the stand-in's.
#[test]
fn an_error_of_the_engine_s_that_a_worker_gives_fails_its_attempt() {
    let record = record_of(&rehearsed("a worker that crashed").unwrap());
    assert_eq!(record["run"]["status"], "failed");
    let attempts = attempts(&record, "refund");
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0]["failure"], crashed());
}

/// A node with no stand-in is answered from the first example of its own kind's manifest, and one with neither a stand-in nor an example stops the rehearsal as `unanswered` at the step that asked for its work, which compares nothing: its record holds the job open and not handed out (scenario §2, §6).
///
/// Scenario: `thin` is rehearsed with 500 cents and no stand-in, expecting `failed`: once beside a manifest of `shop.refund` with two examples of different outputs, after the manifest of another kind with an example of its own, which a node that is never reached names, and once beside one with none.
///
/// Expected behavior:
/// - with the examples, the run completes, and `refund` emitted the output of `shop.refund`'s first example; the difference of `status` is found;
/// - without, the rehearsal stops as `unanswered` at `refund`, with no difference, and the record's run is `running`, with `refund`'s job open and not handed out.
#[test]
fn a_node_is_answered_from_its_example_or_the_rehearsal_stops_unanswered() {
    let with_example = rehearsed("big, with an example, expecting failed").unwrap();
    let record = record_of(&with_example);
    let refunded = (record["tokens"].as_array().unwrap().iter())
        .find(|token| token["node"] == "refund")
        .map(|token| token["payload"].clone());
    assert_eq!(refunded, Some(json!({"refund_id": "r0"})));
    let Rehearsed::Ended {
        scenario: _,
        arrivals: _,
        record: _,
        differences,
    } = with_example
    else {
        panic!("{with_example:?}");
    };
    assert_eq!(differences.len(), 1);

    let without = rehearsed("big, with no example, expecting failed").unwrap();
    let record = record_of(&without);
    let Rehearsed::Unanswered {
        scenario: _,
        node,
        arrivals: _,
        record: _,
        differences,
    } = without
    else {
        panic!("{without:?}");
    };
    assert_eq!((node.0.as_str(), differences.len()), ("refund", 0));
    assert_eq!(record["run"]["status"], "running");
    let open = record["run"]["open"].as_array().unwrap();
    assert_eq!(
        (
            open.len(),
            &open[0]["open"],
            &open[0]["node"],
            &open[0]["handed_out"]
        ),
        (1, &json!("job"), &json!("refund"), &json!(false))
    );
}

/// What is due soonest goes first, and of two that are due at one instant, the one that was owed first: what a step's commands call for is owed in their order, which is the document's, and what an earlier step called for was owed before what a later one calls for (scenario §4, machine §6). Neither the order of the ids nor that of the keys decides.
///
/// Scenario: a start and two waits after it, `b` and then `a`, in that order in the nodes and in the edges, are rehearsed: with `b` of 60 seconds and `a` of 30, and with both of 60. Then a start, `x` of 30 seconds and `y` of 30 after it, and `z` of 60 after the start: `z`, owed at the start, and `y`, owed 30 seconds later, are due at one instant.
///
/// Expected behavior:
/// - the waits emit in the order `a`, `b` where `a` is sooner, and `b`, `a` where both are due at one instant;
/// - `x` emits, then `z`, then `y`, though `y`'s id is the lesser.
#[test]
fn what_is_due_soonest_goes_first_and_at_one_instant_what_was_owed_first() {
    for (name, order) in [
        ("a sooner", ["a", "b"].as_slice()),
        ("both at one instant", ["b", "a"].as_slice()),
        (
            "both at one instant, owed apart",
            ["x", "z", "y"].as_slice(),
        ),
    ] {
        let record = record_of(&rehearsed(name).unwrap());
        let emitted = (tokens(&record).into_iter())
            .map(|(node, _)| node)
            .filter(|node| node != "start")
            .collect::<Vec<_>>();
        assert_eq!(emitted, order, "{name}");
    }
}
