// SPDX-License-Identifier: Apache-2.0
//! The record after an attempt is handed out (record §1, §2.3, local §4): the attempt says when, and which worker it was handed out to, where it was handed out to one; the run's job says that it is handed out; and a step after it keeps what it wrote.

use std::num::NonZeroU32;
use std::time::Duration;

use kinegraph_machine::{attempt_key, record_after, record_handed_out};
use runs::record::{Attempt, Open, Record};
use runs::{AttemptKey, Instant};
use serde_json::{Value, json};

use super::{
    Definitions, firing, hour, job, number, other_worker, recorded, records, seen, worker,
};
use crate::effects::refund as refund_manifest;
use crate::settlements::{Again, refunds, settlement};
use crate::{attempt_settled, graph_beside};

/// Returns the key of attempt `number` at `refund`'s job in the run `r1`.
fn refund(number: u32) -> AttemptKey {
    attempt_key(&job("refund"), NonZeroU32::new(number).unwrap())
}

/// Returns the instant `seconds` seconds after 09:30.
fn after(seconds: u64) -> Instant {
    hour(0).later_by(Duration::from_secs(seconds))
}

/// Returns the attempts that `refund`'s firing holds in `record`.
fn attempts(record: &Record) -> Vec<Attempt> {
    (firing(record, "refund").work.as_ref()).map_or_else(Vec::new, |work| work.attempts.clone())
}

/// Returns whether each job that `record`'s run waits for says that it is handed out, in their order.
fn handed_out(record: &Record) -> Vec<bool> {
    (record.run.open.iter())
        .filter_map(|open| match open {
            Open::Job {
                node: _,
                tag: _,
                key: _,
                kind: _,
                handed_out,
            } => Some(*handed_out),
            Open::Timer {
                node: _,
                tag: _,
                key: _,
                name: _,
                at: _,
            } => None,
        })
        .collect()
}

/// A hand-out writes the attempt's worker and the instant at which it was handed out, says that its job is handed out, and changes the firing and the run's own fields, each at the record's next number, and no other part (record §1, §2.3).
///
/// Scenario: a run of `refunding` starts at 09:30, so `refund`'s attempt 1 is asked for; it is handed out 10 seconds later to the worker `w1` of the build `b1`, and, from the same record, to the worker `w2` of the build `b2` instead.
///
/// Expected behavior:
/// - the record's number goes from 2, after the run's first step, to 3;
/// - `refund`'s attempt 1 names `w1` of `b1`, was handed out 10 seconds after 09:30, is ready at 09:30 as it was, and has not ended; `refund` is changed at 3;
/// - handed out to `w2` of `b2` instead, it names `w2` of `b2`;
/// - the run's job says that it is handed out, and the run's own fields are changed at 3, and are otherwise as they were;
/// - `start`, `after` and every token are as they were, at 2;
/// - every part passes its definition in the published schema.
#[test]
fn a_hand_out_writes_the_worker_and_the_instant_and_changes_two_parts() {
    let first = &records(
        &refunds(&json!({})),
        &[crate::started("start", json!({}))],
        &seen(),
    )[0];
    let handed = record_handed_out(first, &refund(1), Some(&worker()), after(10));
    assert_eq!((first.number, handed.number), (number(2), number(3)));
    assert_eq!(
        attempts(&handed),
        [Attempt {
            attempt: NonZeroU32::MIN,
            worker: Some(worker()),
            ready_at: hour(0),
            handed_out_at: Some(after(10)),
            ended_at: None,
            failure: None,
        }]
    );
    let other = other_worker();
    let elsewhere = record_handed_out(first, &refund(1), Some(&other), after(10));
    assert_eq!(attempts(&elsewhere)[0].worker, Some(other));
    assert_eq!(firing(&handed, "refund").changed, number(3));
    assert_eq!(
        (handed_out(first), handed_out(&handed)),
        (vec![false], vec![true])
    );
    assert_eq!(handed.run.changed, number(3));
    let mut run = handed.run.clone();
    for open in &mut run.open {
        if let Open::Job {
            node: _,
            tag: _,
            key: _,
            kind: _,
            handed_out,
        } = open
        {
            *handed_out = false;
        }
    }
    run.changed = number(2);
    assert_eq!(run, first.run);
    for node in ["start", "after"] {
        assert_eq!(firing(&handed, node), firing(first, node));
    }
    assert_eq!(handed.tokens, first.tokens);
    assert_eq!(Definitions::published().unmet(&handed), []);
}

/// The server's own work is handed out at the instant at which the server begins it, and names no worker (record §2.3, local §4).
///
/// Scenario: a run of `refunding` starts at 09:30, and `refund`'s attempt 1 is handed out 10 seconds later with no worker.
///
/// Expected behavior:
/// - the attempt was handed out 10 seconds after 09:30 and names no worker, and its job says that it is handed out;
/// - written as JSON, the attempt holds `attempt`, `ready_at` and `handed_out_at`, in that order, and every part passes its definition in the published schema.
#[test]
fn the_server_s_own_work_is_handed_out_naming_no_worker() {
    let first = &records(
        &refunds(&json!({})),
        &[crate::started("start", json!({}))],
        &seen(),
    )[0];
    let handed = record_handed_out(first, &refund(1), None, after(10));
    let attempt = attempts(&handed);
    assert_eq!(
        attempt
            .iter()
            .map(|attempt| (&attempt.worker, attempt.handed_out_at))
            .collect::<Vec<_>>(),
        [(&None, Some(after(10)))]
    );
    assert_eq!(handed_out(&handed), [true]);
    assert_eq!(
        serde_json::to_string(&attempt[0]).unwrap(),
        format!(
            r#"{{"attempt":1,"ready_at":"{}","handed_out_at":"{}"}}"#,
            hour(0),
            after(10)
        )
    );
    assert_eq!(Definitions::published().unmet(&handed), []);
}

/// A hand-out of an attempt that is not the newest of a job that the record holds open, that has ended, or that is handed out already, gives the record as it stood, with its number.
///
/// Scenario: a run of `refunding` starts at 09:30, and attempt 1 of `refund` is handed out at 09:30:10; and the same run's attempt 1 settles at 10:30 with `shop.busy`, which may be tried again, so attempt 2 is asked for. No step leaves a job open whose newest attempt has ended, so that record is made by hand from the start's: its attempt 1 ended at 10:30, and its job still open.
///
/// Expected behavior:
/// - handing attempt 1 out again, at 09:30:20 to another worker, gives the record after the first hand-out;
/// - after the start, a hand-out of attempt 2, which the record does not hold, and one of attempt 1 of a record whose run waits for no job, each give that record;
/// - a hand-out of attempt 1 of the record in which it has ended while its job is open gives that record;
/// - after the settlement, a hand-out of attempt 1, which is no longer the newest, gives that record.
#[test]
fn a_hand_out_of_no_attempt_that_waits_gives_the_record_as_it_stood() {
    let graph = refunds(&json!({}));
    let written = records(
        &graph,
        &[
            crate::started("start", json!({})),
            attempt_settled(
                "refund",
                1,
                settlement("shop.busy", &Value::Null, Again::May),
            ),
        ],
        &seen(),
    );
    let first = &written[0];
    let handed = record_handed_out(first, &refund(1), Some(&worker()), after(10));
    let other = other_worker();
    assert_eq!(
        record_handed_out(&handed, &refund(1), Some(&other), after(20)),
        handed
    );
    assert_eq!(
        record_handed_out(first, &refund(2), Some(&worker()), after(10)),
        *first
    );
    let mut closed = first.clone();
    closed.run.open.clear();
    assert_eq!(
        record_handed_out(&closed, &refund(1), Some(&worker()), after(10)),
        closed
    );
    let mut ended = first.clone();
    for firing in &mut ended.firings {
        if let Some(newest) = firing.newest_mut() {
            newest.ended_at = Some(hour(1));
        }
    }
    assert_eq!(
        record_handed_out(&ended, &refund(1), Some(&worker()), hour(2)),
        ended
    );
    let settled_record = &written[1];
    assert_eq!(
        record_handed_out(settled_record, &refund(1), Some(&worker()), hour(2)),
        *settled_record
    );
}

/// A step after a hand-out keeps what it wrote: the attempt that was handed out keeps its worker and its instant when it ends, the next attempt is not handed out, and a step that changes nothing writes the record as the hand-out left it (record §1, §2.3, §2.6).
///
/// Scenario: a run of `refunding` starts at 09:30, and `refund`'s attempt 1 is handed out at 09:30:10 to `w1`; at 10:30 attempt 1 settles with `shop.busy`, which may be tried again, so attempt 2 is asked for; attempt 2 is handed out at 10:30:10 to `w1`; and at 11:30 the settlement of attempt 1 arrives again.
///
/// Expected behavior:
/// - after the settlement, attempt 1 names `w1`, was handed out at 09:30:10 and ended at 10:30; attempt 2 is not handed out, and the job says that it is not;
/// - after the second hand-out, the job says that it is handed out;
/// - the settlement that arrives again changes no state, and the record after it is the record of the second hand-out, with its number.
#[test]
fn a_step_after_a_hand_out_keeps_what_it_wrote() {
    let graph = refunds(&json!({}));
    let busy = attempt_settled(
        "refund",
        1,
        settlement("shop.busy", &Value::Null, Again::May),
    );
    let steps = recorded(
        &graph,
        &[
            crate::started("start", json!({})),
            busy.clone(),
            busy.clone(),
        ],
        &seen(),
    );
    let handed = record_handed_out(&steps[0].1, &refund(1), Some(&worker()), after(10));
    let settled_record = record_after(&handed, &graph, &busy, hour(1), &steps[1].0, &seen());
    let [one, two] = attempts(&settled_record).try_into().unwrap();
    assert_eq!(
        (one.worker, one.handed_out_at, one.ended_at),
        (Some(worker()), Some(after(10)), Some(hour(1)))
    );
    assert_eq!((two.worker, two.handed_out_at), (None, None));
    assert_eq!(handed_out(&settled_record), [false]);
    let again = record_handed_out(
        &settled_record,
        &refund(2),
        Some(&worker()),
        hour(1).later_by(Duration::from_secs(10)),
    );
    assert_eq!(handed_out(&again), [true]);
    assert_eq!(steps[2].0.state, steps[1].0.state);
    let quiet = record_after(&again, &graph, &busy, hour(2), &steps[2].0, &seen());
    assert_eq!(quiet, again);
}

/// A hand-out says that its own job is handed out and no other, and a step after it says the same of each job from its newest attempt (record §2.6).
///
/// Scenario: a run of a graph whose start fires two effects of `shop.refund`, `refund` and `second`, starts at 09:30, so both jobs are open; `refund`'s attempt 1 is handed out at 09:30:10; then, at 10:30, `second`'s attempt 1 settles with `shop.busy`, which may be tried again.
///
/// Expected behavior:
/// - after the hand-out, the run's jobs say `[true, false]`, in the order of its entries, `refund`'s and then `second`'s, and `second`'s firing is as it was, with the number at which it last changed;
/// - after the settlement, `refund`'s job still says that it is handed out, and `second`'s says that it is not.
#[test]
fn a_hand_out_says_its_own_job_is_handed_out_and_no_other() {
    let graph = graph_beside(
        &json!({
            "kinegraph": 1,
            "name": "refunds",
            "nodes": [
                {"id": "start", "kind": "on_start@1"},
                {"id": "refund", "kind": "shop.refund@1", "with": {"order_id": {"$expr": "\"o1\""}}},
                {"id": "second", "kind": "shop.refund@1", "with": {"order_id": {"$expr": "\"o2\""}}}
            ],
            "edges": [{"from": "start", "to": "refund"}, {"from": "start", "to": "second"}]
        }),
        &[refund_manifest()],
    );
    let busy = attempt_settled(
        "second",
        1,
        settlement("shop.busy", &Value::Null, Again::May),
    );
    let steps = recorded(
        &graph,
        &[crate::started("start", json!({})), busy.clone()],
        &seen(),
    );
    let first = &steps[0].1;
    let handed = record_handed_out(first, &refund(1), Some(&worker()), after(10));
    assert_eq!(handed_out(&handed), [true, false]);
    assert_eq!(firing(&handed, "second"), firing(first, "second"));

    let settled_record = record_after(&handed, &graph, &busy, hour(1), &steps[1].0, &seen());

    assert_eq!(handed_out(&settled_record), [true, false]);
}

/// No attempt is handed out before it is ready: a hand-out at an instant before the attempt's `ready_at` gives the record as it stood, and one at its `ready_at` hands it out (worker §4, record §2.3).
///
/// Scenario: a run of `refunding` starts at 09:30, and at 10:30 `refund`'s attempt 1 settles with `shop.busy`, which may be tried again after 60 seconds, so attempt 2 is asked for, ready at 10:31; attempt 2 is handed out at 10:30:30, and then at 10:31.
///
/// Expected behavior:
/// - attempt 2 is ready at 10:31;
/// - the hand-out at 10:30:30 gives the record after the settlement, with its number;
/// - the hand-out at 10:31 says that attempt 2 was handed out at 10:31, and its job that it is handed out.
#[test]
fn no_attempt_is_handed_out_before_it_is_ready() {
    let busy = attempt_settled(
        "refund",
        1,
        settlement(
            "shop.busy",
            &Value::Null,
            Again::After(Duration::from_secs(60)),
        ),
    );
    let written = records(
        &refunds(&json!({})),
        &[crate::started("start", json!({})), busy],
        &seen(),
    );
    let settled_record = &written[1];
    let ready = hour(1).later_by(Duration::from_secs(60));
    assert_eq!(attempts(settled_record)[1].ready_at, ready);

    let early = record_handed_out(
        settled_record,
        &refund(2),
        Some(&worker()),
        hour(1).later_by(Duration::from_secs(30)),
    );
    let on_time = record_handed_out(settled_record, &refund(2), Some(&worker()), ready);

    assert_eq!(early, *settled_record);
    assert_eq!(attempts(&on_time)[1].handed_out_at, Some(ready));
    assert_eq!(handed_out(&on_time), [true]);
}
