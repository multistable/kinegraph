// SPDX-License-Identifier: Apache-2.0
//! What a rehearsal answers in place of a node's work (scenario §2, §4, §6): a stand-in's answer by the attempt's number, an error that the engine makes, the kind's first example, and a node with neither, at which the rehearsal stops; and the order in which what is owed is due.

use kinegraph_rehearsal::rehearse;
use kinegraph_rehearsals::Rehearsed;
use serde_json::{Value, json};

use super::fixtures::{
    Example, Guarded, START, attempts, fitted_to, record_of, rehearsed, scenario, thin, tokens,
    waits,
};

/// Each attempt is answered from the node's stand-in by its number, an attempt past the list's end by its last, at the instant from which it may start, so a wait before another attempt passes on the held clock; and the record hands out no job: an attempt ends at the instant from which it may start (scenario §2, §4, §6).
///
/// Scenario: `thin` is rehearsed with 500 cents, so `refund` is asked for, whose retry makes 3 attempts with a first wait of 1.5 seconds that doubles: once with the stand-in `shop.busy`, that another attempt could help, then an output; once with `shop.refused`, saying the same, then `shop.busy`.
///
/// Expected behavior:
/// - the first run completes after two attempts, which ended at its start and 1.5 seconds later, the first `shop.busy` and the second with no failure;
/// - the second run fails after three attempts, `shop.refused`, `shop.busy` and `shop.busy`, which ended at its start, 1.5 seconds later and 4.5 seconds later.
#[test]
fn an_attempt_is_answered_by_its_number_and_past_the_list_by_its_last() {
    let busy = json!({"error": {"type": "shop.busy", "message": "The desk is closed.", "retryable": true}});
    let refused = json!({"error": {
        "type": "shop.refused",
        "message": "The desk refused the refund.",
        "retryable": true,
        "details": {"reason": "late"}
    }});
    for (answers, status, ended, failed) in [
        (
            json!([busy, {"output": {"refund_id": "r1"}}]),
            "completed",
            vec![START, "2000-01-01T00:00:01.5Z"],
            vec![json!("shop.busy"), Value::Null],
        ),
        (
            json!([refused, busy]),
            "failed",
            vec![START, "2000-01-01T00:00:01.5Z", "2000-01-01T00:00:04.5Z"],
            vec![
                json!("shop.refused"),
                json!("shop.busy"),
                json!("shop.busy"),
            ],
        ),
    ] {
        let record = record_of(&rehearsed(&json!({
            "event": {"cents": 500},
            "stand_ins": {"refund": {"attempts": answers}}
        })));
        assert_eq!(record["run"]["status"], status);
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
        assert_eq!(read("failure", Some("type")), failed);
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
    let error = json!({
        "type": "failure.violated",
        "message": "m",
        "retryable": false,
        "details": {"at": "/a", "expected": "a text", "found": "number"}
    });
    let record = record_of(&rehearsed(&json!({
        "event": {"cents": 500},
        "stand_ins": {"refund": {"error": error}}
    })));
    assert_eq!(record["run"]["status"], "failed");
    let attempts = attempts(&record, "refund");
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0]["failure"], error);
}

/// A node with no stand-in is answered from its kind's first example, and one with neither a stand-in nor an example stops the rehearsal as `unanswered` at the step that asked for its work, which compares nothing: its record holds the job open and not handed out (scenario §2, §6).
///
/// Scenario: `thin` is rehearsed with 500 cents and no stand-in, expecting `failed`: once beside a manifest of `shop.refund` with an example, and once beside one with none.
///
/// Expected behavior:
/// - with the example, the run completes, and `refund` emitted the example's output; the difference of `status` is found;
/// - without, the rehearsal stops as `unanswered` at `refund`, with no difference, and the record's run is `running`, with `refund`'s job open and not handed out.
#[test]
fn a_node_is_answered_from_its_example_or_the_rehearsal_stops_unanswered() {
    let more = scenario(&json!({"event": {"cents": 500}, "expect": {"status": "failed"}}));
    let with_example = rehearse(&fitted_to(&thin(), Example::Given, &more)).unwrap();
    let record = record_of(&with_example);
    let refunded = (record["tokens"].as_array().unwrap().iter())
        .find(|token| token["node"] == "refund")
        .map(|token| token["payload"].clone());
    assert_eq!(refunded, Some(json!({"refund_id": "r0"})));
    let Rehearsed::Ended {
        scenario: _,
        record: _,
        differences,
    } = with_example
    else {
        panic!("{with_example:?}");
    };
    assert_eq!(differences.len(), 1);

    let without = rehearse(&fitted_to(&thin(), Example::None, &more)).unwrap();
    let record = record_of(&without);
    let Rehearsed::Unanswered {
        scenario: _,
        node,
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

/// What is due soonest goes first, and of two that are due at one instant, the one that was owed first: what a step's commands call for is owed in their order, which is the document's (scenario §4, machine §6).
///
/// Scenario: a start and two waits after it, `a` and `b`, in that order, are rehearsed: with `a` of 60 seconds and `b` of 30, and with both of 60.
///
/// Expected behavior:
/// - the waits emit in the order `b`, `a` where `b` is sooner, and `a`, `b` where both are due at one instant.
#[test]
fn what_is_due_soonest_goes_first_and_at_one_instant_what_was_owed_first() {
    for (a_seconds, b_seconds, first) in [(60, 30, "b"), (60, 60, "a")] {
        let fitted = fitted_to(
            &waits(a_seconds, b_seconds, Guarded::No),
            Example::None,
            &scenario(&json!({})),
        );
        let record = record_of(&rehearse(&fitted).unwrap());
        let order = (tokens(&record).into_iter())
            .map(|(node, _)| node)
            .filter(|node| node != "start")
            .collect::<Vec<_>>();
        let second = if first == "a" { "b" } else { "a" };
        assert_eq!(order, [first, second]);
    }
}
