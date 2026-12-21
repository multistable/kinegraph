// SPDX-License-Identifier: Apache-2.0
//! A wait and its timer, against machine §5.2, §5.5 and §6 and kinds §4: the step that fires a wait sets its timer and holds the run open, and the step that takes the timer's `timer_fired` settles the wait, emits, and goes on.

use std::collections::BTreeSet;
use std::num::NonZeroU32;

use graphs::Name;
use kinegraph_machine::{finish_key, root_tag, timer_key};
use runs::{
    AttemptKey, Command, Ended, Firing, Instant, Occurrence, OpenTimer, Reached, RunId, Settlement,
    State, Status, Taken, TimerKey, TimerName,
};
use serde_json::json;

use crate::{graph, now, started, step, step_at};

/// Returns the firing of `node` under the root tag.
fn firing(node: &str) -> Firing {
    Firing {
        node: Name(node.to_owned()),
        tag: root_tag(),
    }
}

/// Returns the key of the first wait timer of the firing of `node` in the run `r1`.
fn key(node: &str) -> TimerKey {
    timer_key(
        &RunId("r1".to_owned()),
        &Name(node.to_owned()),
        &root_tag(),
        TimerName::Wait,
        NonZeroU32::MIN,
    )
}

/// Returns the instant written `text`.
fn at(text: &str) -> Instant {
    text.parse().unwrap()
}

/// Returns a document of a start, a wait `hold` of a day after it, and a transform `done` after the wait, with the output `{"done": true}`.
fn held() -> check::Graph {
    graph(&json!({
        "kinegraph": 1,
        "name": "held",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "hold", "kind": "wait@1", "with": {"duration_seconds": 86400}},
            {"id": "done", "kind": "transform@1", "with": {"value": true}}
        ],
        "edges": [{"from": "start", "to": "hold"}, {"from": "hold", "to": "done"}],
        "output": {"done": true}
    }))
}

/// Returns the state of the run of [`held`] after the step that starts it.
fn waiting() -> State {
    step(&held(), None, &started("start", json!({})))
        .unwrap()
        .state
}

/// The step that fires a wait sets its timer, to the step's `now` and the wait's `duration_seconds` more, and the run stays open, waiting for it.
///
/// Scenario: the run of a start, a wait `hold` of 86,400 seconds and a transform `done` after it starts at 2026-12-21T09:30:00Z.
///
/// Expected behavior:
/// - the one command is `set_timer`, under the key `["r1",["hold",[]],"wait",1]`, at 2026-12-22T09:30:00Z;
/// - the state holds that timer open, named `wait`, of the firing of `hold`, set at the step's `now` and set to that instant;
/// - `hold` is running, `done` is pending, and the run is running, with no `finish`.
#[test]
fn a_wait_sets_its_timer_and_holds_the_run_open() {
    let made = step(&held(), None, &started("start", json!({}))).unwrap();
    let end = at("2026-12-22T09:30:00Z");
    assert_eq!(
        made.commands,
        vec![Command::SetTimer {
            key: key("hold"),
            at: end
        }]
    );
    assert_eq!(key("hold").0, r#"["r1",["hold",[]],"wait",1]"#);
    let timer = OpenTimer {
        name: TimerName::Wait,
        firing: firing("hold"),
        set_at: now(),
        at: end,
    };
    assert_eq!(made.state.timers.get(&key("hold")), Some(&timer));
    assert_eq!(made.state.firings[&firing("hold")], Reached::Running);
    assert_eq!(made.state.firings[&firing("done")], Reached::Pending);
    assert_eq!(made.state.status, Status::Running);
}

/// The step that takes a wait's `timer_fired` settles the wait as succeeded, emits on `main` when it resumed and how long the wait was set for, fires what becomes ready, and ends a run that is then quiet; a timer that fires late gives the wait that was set.
///
/// Scenario: the run of [`held`] waits; its timer fires five seconds after the instant that it was set to, at 2026-12-22T09:30:05Z.
///
/// Expected behavior:
/// - `hold` has succeeded on `main`, and emitted `{"resumed_at": "2026-12-22T09:30:05Z", "waited_seconds": 86400}` on it, an integer since the wait was whole seconds;
/// - the timer is closed, and its key is taken;
/// - `done` has succeeded, the run has completed, and the one command is `finish`, completed with `{"done": true}`.
#[test]
fn a_wait_s_timer_settles_it_and_emits_when_it_resumed_and_how_long_it_waited() {
    let fired = Occurrence::TimerFired { key: key("hold") };
    let resumed = at("2026-12-22T09:30:05Z");
    let made = step_at(&held(), Some(&waiting()), &fired, resumed).unwrap();
    let active = BTreeSet::from([Name::main()]);
    assert_eq!(
        made.state.firings[&firing("hold")],
        Reached::Succeeded {
            active: active.clone()
        }
    );
    let token = made
        .state
        .tokens
        .iter()
        .find(|token| token.node.0 == "hold")
        .unwrap();
    assert_eq!(token.port, Name::main());
    assert_eq!(
        token.payload,
        json!({"resumed_at": "2026-12-22T09:30:05Z", "waited_seconds": 86400})
    );
    assert!(token.payload["waited_seconds"].is_i64());
    assert!(made.state.timers.is_empty());
    assert!(
        made.state
            .taken
            .contains(&Taken::TimerFired { key: key("hold") })
    );
    assert_eq!(
        made.state.firings[&firing("done")],
        Reached::Succeeded { active }
    );
    assert_eq!(made.state.status, Status::Completed);
    assert_eq!(
        made.commands,
        vec![Command::Finish {
            key: finish_key(&RunId("r1".to_owned())),
            ended: Ended::Completed {
                output: json!({"done": true})
            }
        }]
    );
}

/// An occurrence that names nothing open in the run changes nothing and records no taken id, and a timer that has fired changes nothing when it fires again.
///
/// Scenario: the run of [`held`] waits; it is handed a `timer_fired` of a timer that it never set, and an `attempt_settled`, which no job of this build can be open for; then its timer fires, and fires again.
///
/// Expected behavior:
/// - the first two each give the state that they were applied to, with no taken id more, and ask for no command;
/// - the timer that fires again gives the state that its first firing gave, and asks for no command.
#[test]
fn an_occurrence_that_names_nothing_open_changes_nothing() {
    let waiting = waiting();
    let never = Occurrence::TimerFired { key: key("done") };
    let settled = Occurrence::AttemptSettled {
        key: AttemptKey(r#"["r1",["done",[]],1]"#.to_owned()),
        settlement: Settlement::Result(json!({})),
    };
    for occurrence in [never, settled] {
        let made = step(&held(), Some(&waiting), &occurrence).unwrap();
        assert_eq!(made.state, waiting, "{occurrence:?}");
        assert!(made.commands.is_empty(), "{occurrence:?}");
    }
    let fired = Occurrence::TimerFired { key: key("hold") };
    let once = step(&held(), Some(&waiting), &fired).unwrap().state;
    let again = step(&held(), Some(&once), &fired).unwrap();
    assert_eq!(again.state, once);
    assert_eq!(again.commands, Vec::new());
}

/// A `timer_fired` of a timer that is open, for a firing that is closed, changes nothing and records no taken id (machine §5.5): a timer that fires for a firing that is closed changes nothing.
///
/// Scenario: the run of [`held`] waits; its state is set by hand so that the wait's firing is in each closed phase in turn, succeeded, failed, skipped, upstream failed and cancelled, and its timer is still open, a state that no step of this build makes; the timer's `timer_fired` is applied to each.
///
/// Expected behavior:
/// - each step gives the state that it was applied to, its timer still open and its key not taken, and asks for no command.
#[test]
fn a_timer_that_fires_for_a_closed_firing_changes_nothing() {
    let closed_phases = [
        Reached::Succeeded {
            active: BTreeSet::from([Name::main()]),
        },
        Reached::Failed {
            error: runs::Error {
                error_type: graphs::EngineErrorType::RunEnded.error_type(),
                message: "Ended.".to_owned(),
                details: None,
            },
        },
        Reached::Skipped,
        Reached::UpstreamFailed,
        Reached::Cancelled,
    ];
    for reached in closed_phases {
        let mut closed = waiting();
        closed.firings.insert(firing("hold"), reached.clone());
        let fired = Occurrence::TimerFired { key: key("hold") };
        let made = step(&held(), Some(&closed), &fired).unwrap();
        assert_eq!(made.state, closed, "{reached:?}");
        assert!(made.state.timers.contains_key(&key("hold")), "{reached:?}");
        let taken = Taken::TimerFired { key: key("hold") };
        assert!(!made.state.taken.contains(&taken), "{reached:?}");
        assert_eq!(made.commands, Vec::new(), "{reached:?}");
    }
}

/// A wait that becomes ready in the step that takes another wait's timer sets its own timer from that step's `now`, however late the first timer fired.
///
/// Scenario: a document of a start, a wait `first` of 60 seconds and a wait `second` of 120 seconds after it; the run starts at 09:30:00, and `first`'s timer, set to 09:31:00, fires seven seconds late, at 09:31:07.
///
/// Expected behavior:
/// - the step's one command is `second`'s `set_timer`, at 09:33:07, that step's `now` and 120 seconds more;
/// - `second`'s open timer is set at 09:31:07 and set to 09:33:07.
#[test]
fn a_wait_that_fires_in_a_timer_s_step_sets_its_timer_from_that_step_s_now() {
    let graph = graph(&json!({
        "kinegraph": 1,
        "name": "two-in-a-chain",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "first", "kind": "wait@1", "with": {"duration_seconds": 60}},
            {"id": "second", "kind": "wait@1", "with": {"duration_seconds": 120}}
        ],
        "edges": [{"from": "start", "to": "first"}, {"from": "first", "to": "second"}]
    }));
    let waiting = step(&graph, None, &started("start", json!({})))
        .unwrap()
        .state;
    let fired = Occurrence::TimerFired { key: key("first") };
    let late = at("2026-12-21T09:31:07Z");
    let made = step_at(&graph, Some(&waiting), &fired, late).unwrap();
    let end = at("2026-12-21T09:33:07Z");
    assert_eq!(
        made.commands,
        vec![Command::SetTimer {
            key: key("second"),
            at: end
        }]
    );
    let timer = &made.state.timers[&key("second")];
    assert_eq!((timer.set_at, timer.at), (late, end));
}

/// The firings that a step starts ask for their commands in the order of the document's nodes, whichever pass made each ready.
///
/// Scenario: a document of a start, a wait `late` of 120 seconds after a transform `t`, then `t`, then a wait `early` of 60 seconds, each of `t` and `early` after the start. The step's first pass fires `t` and `early`, and its second fires `late`, which the document writes first.
///
/// Expected behavior:
/// - the step asks `set_timer` for `late`, at 09:32:00, and then for `early`, at 09:31:00.
#[test]
fn waits_set_their_timers_in_the_document_s_order() {
    let graph = graph(&json!({
        "kinegraph": 1,
        "name": "two-waits",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "late", "kind": "wait@1", "with": {"duration_seconds": 120}},
            {"id": "t", "kind": "transform@1", "with": {"value": true}},
            {"id": "early", "kind": "wait@1", "with": {"duration_seconds": 60}}
        ],
        "edges": [
            {"from": "t", "to": "late"},
            {"from": "start", "to": "t"},
            {"from": "start", "to": "early"}
        ]
    }));
    let made = step(&graph, None, &started("start", json!({}))).unwrap();
    assert_eq!(
        made.commands,
        vec![
            Command::SetTimer {
                key: key("late"),
                at: at("2026-12-21T09:32:00Z")
            },
            Command::SetTimer {
                key: key("early"),
                at: at("2026-12-21T09:31:00Z")
            },
        ]
    );
}

/// A state with a timer open is written and read back as itself, and its timer fires from the snapshot as it fires from the live state.
///
/// Scenario: the run of [`held`] waits; its state is written as JSON and read back; the timer's `timer_fired` is applied to each.
///
/// Expected behavior:
/// - the snapshot is the same state, written as the same text;
/// - the two steps are the same.
#[test]
fn a_snapshot_with_a_timer_open_is_read_back_as_itself() {
    let live = waiting();
    let snapshot: State = serde_json::from_value(serde_json::to_value(&live).unwrap()).unwrap();
    assert_eq!(snapshot, live);
    assert_eq!(
        serde_json::to_string(&snapshot).unwrap(),
        serde_json::to_string(&live).unwrap()
    );
    let fired = Occurrence::TimerFired { key: key("hold") };
    assert_eq!(
        step(&held(), Some(&snapshot), &fired),
        step(&held(), Some(&live), &fired)
    );
}
