// SPDX-License-Identifier: Apache-2.0
//! Each firing as a record holds it (record §2.2): its phase with its instants, its work and the attempts at it (record §2.3).

use std::time::Duration;

use graphs::EngineErrorType;
use kinegraph_machine::{Step, record_after};
use runs::record::{OutsideWork, Phase, Status};
use runs::{Ended, Made, Occurrence, RunId, Settled, Settlement};
use serde_json::{Value, json};

use super::{
    Definitions, attempt, configuration, failure_of, firing, hour, ports, recorded, records, seen,
};
use crate::effects::{refund, refunding};
use crate::settlements::{Again, failure, refunds};
use crate::{attempt_settled, attempt_settled_as, graph, graph_beside, started, step_at};

/// A firing keeps the instant at which it started and the one at which it settled; one that starts and settles in one step does both at its instant, and a firing that did no work has no instant.
///
/// Scenario: a run of `refunding` starts at 09:30; at 10:30 attempt 1 of `refund` settles with a result that passes, and `after` fires in the same step; at 11:30 the same settlement arrives again.
///
/// Expected behavior:
/// - after the start, `start` succeeded on `main`, started and settled at 09:30; `refund` is running, started at 09:30; `after` is pending;
/// - after the settlement, `refund` succeeded on `main`, started at 09:30 and settled at 10:30, and `after` succeeded on `main`, started and settled at 10:30;
/// - after the settlement that arrives again, the record is the one before it, with its number.
#[test]
fn a_firing_keeps_the_instants_at_which_it_started_and_settled() {
    let graph = refunds(&json!({}));
    let result = Settlement::Result(json!({"refund_id": "x1"}));
    let written = records(
        &graph,
        &[
            started("start", json!({})),
            attempt_settled("refund", 1, result.clone()),
            attempt_settled("refund", 1, result),
        ],
        &seen(),
    );
    let succeeded = |started_at, ended_at| Phase::Succeeded {
        ports: ports(&["main"]),
        started_at,
        ended_at,
    };
    assert_eq!(
        firing(&written[0], "start").phase,
        succeeded(hour(0), hour(0))
    );
    assert_eq!(
        firing(&written[0], "refund").phase,
        Phase::Running {
            started_at: hour(0)
        }
    );
    assert_eq!(firing(&written[0], "after").phase, Phase::Pending);
    assert_eq!(
        firing(&written[1], "refund").phase,
        succeeded(hour(0), hour(1))
    );
    assert_eq!(
        firing(&written[1], "after").phase,
        succeeded(hour(1), hour(1))
    );
    assert_eq!(written[2], written[1]);
}

/// A firing's work holds the configuration as it was resolved, and every attempt at its job, each ended when it settled and with the failure that the step made of it; it is kept after the job closes.
///
/// Scenario: a run of `refunding`, whose kind tries its work three times, starts at 09:30; attempt 1 settles at 10:30 with `shop.busy`, which may be tried again after 60 seconds, attempt 2 at 11:30 with a `shop.refused` whose `reason` is a number, and attempt 3 at 12:30 with a result that passes.
///
/// Expected behavior:
/// - after the start, `refund`'s work is `{"order_id": "o1"}`, with no secret, and attempt 1, ready at 09:30, which has not ended;
/// - at the end, its work is the same configuration, with attempt 1 ended at 10:30 with the `shop.busy` as it was settled, which may be tried again after 60 seconds, attempt 2 ready 60 seconds after 10:30, the wait that the failure named, and ended at 11:30 with `failure.violated` at `/details/reason`, expecting "text", with `number` found, which may be tried again as the failure said, and attempt 3 ready 3 seconds after 11:30, the retry's second wait, and ended at 12:30 with no failure, while no job is open.
#[test]
fn an_effect_keeps_its_configuration_and_every_attempt_after_its_job_closes() {
    let graph = refunds(&json!({}));
    let busy = failure(
        "shop.busy",
        &Value::Null,
        Again::After(Duration::from_secs(60)),
    );
    let written = recorded(
        &graph,
        &[
            started("start", json!({})),
            attempt_settled("refund", 1, busy.clone()),
            attempt_settled(
                "refund",
                2,
                failure("shop.refused", &json!({"reason": 5}), Again::May),
            ),
            attempt_settled("refund", 3, Settlement::Result(json!({"refund_id": "x1"}))),
        ],
        &seen(),
    );
    let work = |attempts| {
        Some(OutsideWork {
            config: configuration(),
            secrets: Vec::new(),
            attempts,
        })
    };
    assert_eq!(
        firing(&written[0].1, "refund").work,
        work(vec![attempt(1, hour(0), None, None)])
    );
    let violated = runs::Failure {
        error: runs::Error {
            error_type: EngineErrorType::FailureViolated.error_type(),
            message:
                "The attempt's failure does not pass what its kind states, or a value's bound."
                    .to_owned(),
            details: json!({"at": "/details/reason", "expected": "text", "found": "number"})
                .as_object()
                .cloned(),
        },
        retryable: true,
        retry_after_seconds: None,
    };
    let (last, record) = &written[3];
    assert_eq!(
        firing(record, "refund").work,
        work(vec![
            attempt(
                1,
                hour(0),
                Some(hour(1)),
                Some(runs::Failure {
                    retryable: true,
                    retry_after_seconds: Some(Duration::from_secs(60)),
                    ..failure_of(&busy).unwrap()
                }),
            ),
            attempt(
                2,
                hour(1).later_by(Duration::from_secs(60)),
                Some(hour(2)),
                Some(violated)
            ),
            attempt(
                3,
                hour(2).later_by(Duration::from_secs(3)),
                Some(hour(3)),
                None
            ),
        ])
    );
    assert!(last.state.jobs.is_empty());
}

/// An attempt that settles with a failure that the engine made of it keeps that failure as it stands (machine §2, record §2.3).
///
/// Scenario: a run of `refunding`, whose kind tries its work three times, starts at 09:30; at 10:30 attempt 1 of `refund` settles with an `attempt.lost` that the engine made, which says that another attempt could help.
///
/// Expected behavior:
/// - `refund`'s attempt 1, ready at 09:30, ended at 10:30 with exactly that failure: `attempt.lost`, its message, `retryable` true, no details and no wait; attempt 2, ready 1.5 seconds after 10:30, the retry's first wait, has not ended.
#[test]
fn an_attempt_keeps_a_made_failure_as_it_stands() {
    let lost = runs::Failure {
        error: runs::Error {
            error_type: EngineErrorType::AttemptLost.error_type(),
            message: "No beat came for 90 seconds.".to_owned(),
            details: None,
        },
        retryable: true,
        retry_after_seconds: None,
    };
    let written = records(
        &refunds(&json!({})),
        &[
            started("start", json!({})),
            attempt_settled_as("refund", 1, Settled::Made(Made::new(lost.clone()).unwrap())),
        ],
        &seen(),
    );
    assert_eq!(
        firing(&written[1], "refund")
            .work
            .as_ref()
            .map(|work| work.attempts.clone()),
        Some(vec![
            attempt(1, hour(0), Some(hour(1)), Some(lost)),
            attempt(2, hour(1).later_by(Duration::from_millis(1500)), None, None),
        ])
    );
}

/// A firing that fails before its first attempt has no work: no job was opened for it, so no configuration was resolved for one (record §2.2).
///
/// Scenario: a run of `refunding` whose `order_id`, which `config` requires, is `input.none`, which gives no value, starts at 09:30.
///
/// Expected behavior:
/// - `refund` failed with `config.violated`, started and settled at 09:30, and has no work.
#[test]
fn a_firing_that_fails_before_its_first_attempt_has_no_work() {
    let graph = graph_beside(
        &refunding(&json!({"order_id": {"$expr": "input.none"}}), &json!({})),
        &[refund()],
    );
    let written = records(&graph, &[started("start", json!({}))], &seen());
    let refund = firing(&written[0], "refund");
    assert!(matches!(
        &refund.phase,
        Phase::Failed { error, started_at, ended_at }
            if error.error_type == EngineErrorType::ConfigViolated.error_type()
                && *started_at == hour(0)
                && *ended_at == hour(0)
    ));
    assert_eq!(refund.work, None);
}

/// Each firing is written at the phase that the state holds, with what that phase holds: a firing that failed with its error, one skipped and one whose in-edge failed with nothing more (record §2.2).
///
/// Scenario: a run of two triggers, `a` and `b`, each with a transform after it, starts from `a` at 09:30; and a run of `refunding`, which tries its work once, starts at 09:30, and attempt 1 settles at 10:30 with `shop.busy`, which may not be tried again.
///
/// Expected behavior:
/// - in the first, `b` and `after_b` are skipped;
/// - in the second, `refund` failed with `shop.busy`, started at 09:30 and settled at 10:30, and its work holds attempt 1, ready at 09:30, ended at 10:30 with the `shop.busy`, which may not be tried again and names no wait; `after` is `upstream_failed`.
#[test]
fn each_firing_is_written_at_the_phase_that_the_state_holds() {
    let two = graph(&json!({
        "kinegraph": 1,
        "name": "two",
        "nodes": [
            {"id": "a", "kind": "on_start@1"},
            {"id": "b", "kind": "on_start@1"},
            {"id": "after_a", "kind": "transform@1", "with": {"value": 1}},
            {"id": "after_b", "kind": "transform@1", "with": {"value": 2}}
        ],
        "edges": [{"from": "a", "to": "after_a"}, {"from": "b", "to": "after_b"}]
    }));
    let written = records(&two, &[started("a", json!({}))], &seen());
    assert_eq!(firing(&written[0], "b").phase, Phase::Skipped);
    assert_eq!(firing(&written[0], "after_b").phase, Phase::Skipped);
    let graph = refunds(&json!({"retry": {"attempts": 1}}));
    let busy = failure("shop.busy", &Value::Null, Again::MayNot);
    let written = records(
        &graph,
        &[
            started("start", json!({})),
            attempt_settled("refund", 1, busy.clone()),
        ],
        &seen(),
    );
    assert_eq!(
        firing(&written[1], "refund").phase,
        Phase::Failed {
            error: failure_of(&busy).unwrap().error,
            started_at: hour(0),
            ended_at: hour(1),
        }
    );
    let attempts = (firing(&written[1], "refund").work.as_ref()).map(|work| work.attempts.clone());
    assert_eq!(
        attempts,
        Some(vec![attempt(
            1,
            hour(0),
            Some(hour(1)),
            Some(runs::Failure {
                retryable: false,
                retry_after_seconds: None,
                ..failure_of(&busy).unwrap()
            }),
        )])
    );
    assert_eq!(firing(&written[1], "after").phase, Phase::UpstreamFailed);
}

/// A run that is cancelled is written `cancelled`, with the instant of the step that asked `finish`, and each firing that the state shows cancelled is written so: with the instant at which it started where it had, and none where it had not, at the instant of the first step that shows it cancelled, keeping its work (foundations §2.4).
///
/// Scenario: a run of `refunding` starts at 09:30, and `refund`'s attempt 1 is asked for. This build's machine makes no step that cancels, so the step at 10:30 is made from the start's by hand: `refund` and `after` cancelled, no job open, the run's status `cancelled`, and `finish` asked with `cancelled`, for an occurrence that names nothing in the run. At 11:30 attempt 1 settles late, with a result that passes, and the machine makes the step of that settlement from the cancelled state.
///
/// Expected behavior:
/// - at 10:30, the run is `cancelled`, ended at 10:30, and waits for nothing;
/// - `refund` is cancelled, started at 09:30 and ended at 10:30, with its work and its attempt 1 as they were, not ended; `after`, which never started, is cancelled at 10:30 with no `started_at`; `start` is as it was;
/// - the run's own fields, each firing and each token at 10:30 pass their definitions in `contracts/schemas/record.v1.json`, the cancelled status and the firing cancelled with no `started_at` among them;
/// - at 11:30, the step changes no state, and the record is the one at 10:30, with its number: the late settlement ends no attempt.
#[test]
fn a_cancelled_run_and_its_cancelled_firings_are_written_so() {
    let graph = refunds(&json!({}));
    let begun = recorded(&graph, &[started("start", json!({}))], &seen());
    let (step, first) = &begun[0];
    let mut state = step.state.clone();
    for node in ["refund", "after"] {
        state
            .firings
            .insert(crate::firing(node), runs::Reached::Cancelled);
    }
    state.jobs.clear();
    state.status = runs::Status::Cancelled;
    let cancelled = Step {
        state,
        commands: vec![runs::Command::Finish {
            key: kinegraph_machine::finish_key(&RunId("r1".to_owned())),
            ended: Ended::Cancelled,
        }],
    };
    let nothing = Occurrence::TimerFired {
        key: runs::TimerKey("nothing".to_owned()),
    };
    let seen = seen();
    let after = record_after(first, &graph, &nothing, hour(1), &cancelled, &seen);
    assert_eq!(after.run.status, Status::Cancelled { ended_at: hour(1) });
    assert_eq!(after.run.open, []);
    assert_eq!(
        firing(&after, "refund").phase,
        Phase::Cancelled {
            started_at: Some(hour(0)),
            ended_at: hour(1),
        }
    );
    assert_eq!(firing(&after, "refund").work, firing(first, "refund").work);
    assert_eq!(
        firing(&after, "after").phase,
        Phase::Cancelled {
            started_at: None,
            ended_at: hour(1),
        }
    );
    assert_eq!(firing(&after, "start"), firing(first, "start"));
    assert_eq!(Definitions::published().unmet(&after), []);
    let late = attempt_settled("refund", 1, Settlement::Result(json!({"refund_id": "x1"})));
    let quiet = step_at(&graph, Some(&cancelled.state), &late, hour(2)).unwrap();
    assert_eq!(quiet.state, cancelled.state);
    let again = record_after(&after, &graph, &late, hour(2), &quiet, &seen);
    assert_eq!(again, after);
}

/// An attempt is ready from the instant that its `run` carried: a first attempt from the instant of the step that asked for it, and another from the instant before which it must not start, after its wait (record §2.3, machine §3, §5.3).
///
/// Scenario: a run of `refunding`, whose retry waits 1.5 seconds before the second attempt, starts at 09:30, and attempt 1 of `refund` settles at 10:30 with `shop.busy`, which may be tried again and names no wait.
///
/// Expected behavior:
/// - attempt 1 is ready at 09:30, the instant of the start's step, which its `run` carried;
/// - attempt 2 is ready 1.5 seconds after 10:30, the instant that its `run` carried, and not at 10:30, the instant of the step that asked for it.
#[test]
fn an_attempt_is_ready_from_the_instant_that_its_run_carried() {
    let written = recorded(
        &refunds(&json!({})),
        &[
            started("start", json!({})),
            attempt_settled("refund", 1, failure("shop.busy", &Value::Null, Again::May)),
        ],
        &seen(),
    );
    let carried: Vec<_> = (written.iter())
        .flat_map(|(step, _)| &step.commands)
        .filter_map(|command| match command {
            runs::Command::Run(asked) => Some(asked.not_before),
            runs::Command::SetTimer { key: _, at: _ }
            | runs::Command::Finish { key: _, ended: _ } => None,
        })
        .collect();
    let second = hour(1).later_by(Duration::from_millis(1500));
    assert_eq!(carried, [hour(0), second]);
    let ready: Vec<_> = (firing(&written[1].1, "refund").work.iter())
        .flat_map(|work| work.attempts.iter().map(|attempt| attempt.ready_at))
        .collect();
    assert_eq!(ready, [hour(0), second]);
}
