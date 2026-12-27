// SPDX-License-Identifier: Apache-2.0
//! The run's own fields as a record holds them (record §2.1), what the run waits for (record §2.6), and how it ended.

use std::collections::BTreeMap;

use graphs::{KindAndVersion, Name, WorkflowName};
use kinegraph_machine::{Seen, record_after, record_at_start, root_tag};
use runs::record::{Open, Run, Status, WrittenBy};
use runs::{Edition, Ended, Labels, Occurrence, RunId, StartKey, TimerName};
use serde_json::{Value, json};

use super::{hour, job, number, recorded, records, seen};
use crate::settlements::{Again, refunds, settlement};
use crate::{attempt_settled, begun, digest, ended, graph, started, step_at, wait_timer};

/// The run's own fields are the state's, with what the runner saw, and what the run waits for; a step that changes none of them leaves the part as it stood, with its number.
///
/// Scenario: a run of `refunding`, which the runner saw started by `ana` with the key `order-42`, starts at 09:30; at 10:30 attempt 1 of `refund` settles with `shop.busy`, which may be tried again, and the step asks for attempt 2.
///
/// Expected behavior:
/// - after the run's first step, the record's number is 2, and the run's own fields are the run `r1` of the workflow `refunds`, the revision's digest, the edition 1, `running`, written by the machine, from the trigger `start`, started by `ana` with the key `order-42`, the input `{}`, started at 09:30, with `refund`'s job open and not handed out, changed at 2;
/// - after the settlement, the record's number is 3, and the run's own fields are the same, started at 09:30 and changed at 2, since the job is still open.
#[test]
fn a_run_s_own_fields_are_the_state_s_with_what_the_runner_saw() {
    let graph = refunds(&json!({}));
    let written = records(
        &graph,
        &[
            started("start", json!({})),
            attempt_settled(
                "refund",
                1,
                settlement("shop.busy", &Value::Null, Again::May),
            ),
        ],
        &seen(),
    );
    let run = Run {
        run: RunId("r1".to_owned()),
        workflow: WorkflowName::written("refunds").unwrap(),
        revision: digest(),
        edition: Some(Edition::One),
        status: Status::Running,
        written_by: WrittenBy::Machine,
        trigger: Name("start".to_owned()),
        started_by: Some("ana".to_owned()),
        key: StartKey::new("order-42".to_owned()),
        labels: Labels::default(),
        input: json!({}),
        started_at: hour(0),
        open: vec![Open::Job {
            node: Name("refund".to_owned()),
            tag: root_tag(),
            key: job("refund"),
            kind: KindAndVersion("shop.refund@1".to_owned()),
            handed_out: false,
        }],
        changed: number(2),
    };
    let numbers: Vec<u64> = written.iter().map(|record| record.number.get()).collect();
    assert_eq!(numbers, [2, 3]);
    assert_eq!(written[0].run, run);
    assert_eq!(written[1].run, run);
}

/// What a run waits for is each job that is open, with whether an attempt at it is handed out, and each timer that is open, with its name and the instant at which it is due (record §2.6).
///
/// Scenario: a run of a wait of a day after a start starts at 09:30; and a run of `refunding` starts at 09:30.
///
/// Expected behavior:
/// - the wait's run waits for the timer `wait` of `hold`, due a day after 09:30;
/// - the run of `refunding` waits for `refund`'s job of `shop.refund@1`, which is not handed out, since a step hands nothing out.
#[test]
fn a_run_waits_for_each_open_job_and_timer() {
    let wait = graph(&json!({
        "kinegraph": 1,
        "name": "held",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "hold", "kind": "wait@1", "with": {"duration_seconds": 86400}}
        ],
        "edges": [{"from": "start", "to": "hold"}]
    }));
    let written = records(&wait, &[started("start", json!({}))], &seen());
    assert_eq!(
        written[0].run.open,
        [Open::Timer {
            node: Name("hold".to_owned()),
            tag: root_tag(),
            key: wait_timer("hold"),
            name: TimerName::Wait,
            at: hour(24),
        }]
    );
    let refunding = records(
        &refunds(&json!({})),
        &[started("start", json!({}))],
        &seen(),
    );
    assert_eq!(
        refunding[0].run.open,
        [Open::Job {
            node: Name("refund".to_owned()),
            tag: root_tag(),
            key: job("refund"),
            kind: KindAndVersion("shop.refund@1".to_owned()),
            handed_out: false,
        }]
    );
}

/// A run that ends holds how it ended, from the step's `finish`, and the instant of that step; after it, the status stays as it was written.
///
/// Scenario: a run of a wait of a day whose output is `{"done": true}` starts at 09:30, and its timer fires at 10:30; and a run of `refunding`, which tries its work once, starts at 09:30, attempt 1 settles at 10:30 with `shop.busy`, which may not be tried again, and the same settlement arrives again at 11:30.
///
/// Expected behavior:
/// - the wait's run is `completed` with the output `{"done": true}`, ended at 10:30, and waits for nothing;
/// - the run of `refunding` is `failed` with the error of its `finish`, ended at 10:30, and is so still after the settlement that arrives again.
#[test]
fn a_run_that_ends_holds_how_it_ended_and_when() {
    let wait = graph(&json!({
        "kinegraph": 1,
        "name": "held",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "hold", "kind": "wait@1", "with": {"duration_seconds": 86400}}
        ],
        "edges": [{"from": "start", "to": "hold"}],
        "output": {"done": true}
    }));
    let completed = records(
        &wait,
        &[
            started("start", json!({})),
            Occurrence::TimerFired {
                key: wait_timer("hold"),
            },
        ],
        &seen(),
    );
    assert_eq!(
        completed[1].run.status,
        Status::Completed {
            output: json!({"done": true}),
            ended_at: hour(1),
        }
    );
    assert_eq!(completed[1].run.open, []);
    let graph = refunds(&json!({"retry": {"attempts": 1}}));
    let busy = settlement("shop.busy", &Value::Null, Again::MayNot);
    let failed = recorded(
        &graph,
        &[
            started("start", json!({})),
            attempt_settled("refund", 1, busy.clone()),
            attempt_settled("refund", 1, busy),
        ],
        &seen(),
    );
    let status = match ended(&failed[1].0) {
        Some(Ended::Failed { error }) => Some(Status::Failed {
            error: error.clone(),
            ended_at: hour(1),
        }),
        Some(Ended::Completed { output: _ } | Ended::Cancelled) | None => None,
    };
    assert_eq!(Some(failed[1].1.run.status.clone()), status);
    assert_eq!(Some(failed[2].1.run.status.clone()), status);
}

/// A start writes the record numbered 1, of the run's own fields alone, `pending`, with no edition and nothing open; the run's first step writes the record numbered 2 from it, `running`, with the edition that the run takes then.
///
/// Scenario: a start of `refunds`, which the runner saw by `ana` with the key `order-42` and the label `team` of `billing`, is kept at 09:30 with the record that it writes; the first step, which takes `started` at 09:30, the instant at which the start was taken (machine §5.1), works its record out from that one.
///
/// Expected behavior:
/// - the start's record is numbered 1, holds no firing and no token, and its run's own fields are those of the run `r1` from the revision's digest, `pending`, written by the machine, with no edition, the label, the input `{}`, started at 09:30, waiting for nothing, changed at 1;
/// - the first step's record is numbered 2: its run's own fields are `running`, of edition 1, with the label, started at the same instant as in the start's record, waiting for `refund`'s job, changed at 2, and its firings are each changed at 2.
#[test]
fn a_start_writes_a_pending_record_and_its_first_step_a_running_one() {
    let graph = refunds(&json!({}));
    let labels = Labels::new(BTreeMap::from([(
        "team".parse().unwrap(),
        "billing".to_owned(),
    )]))
    .unwrap();
    let seen = Seen {
        labels: labels.clone(),
        ..seen()
    };
    let start = started("start", json!({}));

    let pending = record_at_start(&digest(), &begun("start", json!({})), hour(0), &seen);
    let step = step_at(&graph, None, &start, hour(0)).unwrap();
    let first = record_after(&pending, &graph, &start, hour(0), &step, &seen);

    assert_eq!(
        (pending.number, &pending.firings, &pending.tokens),
        (number(1), &Vec::new(), &Vec::new())
    );
    assert_eq!(
        pending.run,
        Run {
            run: RunId("r1".to_owned()),
            workflow: WorkflowName::written("refunds").unwrap(),
            revision: digest(),
            edition: None,
            status: Status::Pending,
            written_by: WrittenBy::Machine,
            trigger: Name("start".to_owned()),
            started_by: Some("ana".to_owned()),
            key: StartKey::new("order-42".to_owned()),
            labels: labels.clone(),
            input: json!({}),
            started_at: hour(0),
            open: Vec::new(),
            changed: number(1),
        }
    );
    assert_eq!(
        (
            first.number,
            &first.run.status,
            first.run.edition,
            &first.run.labels,
            first.run.started_at,
            first.run.open.len(),
            first.run.changed
        ),
        (
            number(2),
            &Status::Running,
            Some(Edition::One),
            &labels,
            pending.run.started_at,
            1,
            number(2)
        )
    );
    assert_ne!(first.firings.len(), 0);
    assert!(
        first
            .firings
            .iter()
            .all(|firing| firing.changed == number(2))
    );
}

/// What the runner saw of a run is read back from the record that its start wrote, as each runner reads it before it writes the record again (record §1).
///
/// Scenario: a start of `refunds`, which the runner saw by `ana` with the key `order-42` and the label `team` of `billing`, is kept at 09:30 with the record that it writes; what the runner saw is read back from that record, and from the record that the first step writes after it.
///
/// Expected behavior:
/// - each gives back what the runner saw: the workflow `refunds`, the key `order-42`, `ana` and the label.
#[test]
fn what_the_runner_saw_is_read_back_from_the_record_that_its_start_wrote() {
    let graph = refunds(&json!({}));
    let labels = Labels::new(BTreeMap::from([(
        "team".parse().unwrap(),
        "billing".to_owned(),
    )]))
    .unwrap();
    let seen = Seen { labels, ..seen() };
    let start = started("start", json!({}));

    let pending = record_at_start(&digest(), &begun("start", json!({})), hour(0), &seen);
    let step = step_at(&graph, None, &start, hour(0)).unwrap();
    let first = record_after(&pending, &graph, &start, hour(0), &step, &seen);

    assert_eq!((Seen::of(&pending), Seen::of(&first)), (seen.clone(), seen));
}
