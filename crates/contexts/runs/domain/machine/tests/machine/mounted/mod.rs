// SPDX-License-Identifier: Apache-2.0
//! The work of a mounted process in a run (machine §5.2 to §5.4, §5.9): how its firing starts, what each occurrence comes to at each phase of its firing, which emissions are refused, and what a step that closes it asks for; in [`failing`], each way in which it closes on `failed`, and what answers for that.

mod failing;

use runs::state::TokenId;
use runs::{
    ArrivalId, Attempt, Command, Emitted, Ended, Occurrence, Reached, Settled, Settlement, State,
    Status, Tag, Taken, Token,
};
use serde_json::{Value, json};

use crate::effects::runs as asked;
use crate::settlements::{Again, failure};
use crate::{
    attempt_settled_as, emitted, ended, firing, graph_beside, now, reached, started, step,
    succeeded, wait_timer,
};
use graphs::Name;
use kinegraph_machine::{Step, attempt_key, job_key, root_tag};

/// Returns the manifest of the mounted process `shop.pack`: its configuration takes a text at `order_id`; it closes on `packed`, with an object whose `boxes` is an integer, or on `lost`, with an object; and it states `shop.busy`, and `shop.bad`, whose `details` require `why`.
pub(crate) fn pack() -> Value {
    json!({
        "manifest": 1,
        "kind": "shop.pack",
        "version": "1",
        "shape": "process",
        "description": "Pack an order.",
        "config": {
            "type": "object",
            "properties": {"order_id": {"type": "string", "x-takes": "expression"}},
            "additionalProperties": false
        },
        "ports": {
            "packed": {
                "closes": true,
                "schema": {
                    "type": "object",
                    "properties": {"boxes": {"type": "integer"}},
                    "required": ["boxes"]
                }
            },
            "lost": {"closes": true, "schema": {"type": "object"}}
        },
        "failures": {
            "shop.busy": {"description": "Busy."},
            "shop.bad": {"description": "Bad.", "details": {"type": "object", "required": ["why"]}}
        },
        "runner": "temporal",
        "timeout_seconds": 60
    })
}

/// Returns the graph of the workflow `packing`: a start; `pack`, a node of [`pack`]'s kind whose `order_id` reads `input.order`; and `sent`, a transform of what `pack` gives, on `packed`; with `more` nodes and `edges` beside them.
pub(crate) fn packing(more: &[Value], edges: &[Value]) -> check::Graph {
    packing_after(json!({"from": "start", "to": "pack"}), more, edges)
}

/// Returns the graph of [`packing`] whose `pack` is after `edge` and not after the start.
fn packing_after(edge: Value, more: &[Value], edges: &[Value]) -> check::Graph {
    let mut nodes = vec![
        json!({"id": "start", "kind": "on_start@1"}),
        json!({"id": "pack", "kind": "shop.pack@1", "with": {"order_id": {"$expr": "input.order"}}}),
        json!({"id": "sent", "kind": "transform@1", "with": {"value": {"$expr": "steps.pack.output"}}}),
    ];
    nodes.extend_from_slice(more);
    let mut all = vec![
        edge,
        json!({"from": "pack", "port": "packed", "to": "sent"}),
    ];
    all.extend_from_slice(edges);
    let document = json!({"kinegraph": 1, "name": "packing", "nodes": nodes, "edges": all});
    graph_beside(&document, &[pack()])
}

/// Returns the step that starts a run of `graph` with the order `o1`.
fn begun(graph: &check::Graph) -> Step {
    step(graph, None, &started("start", json!({"order": "o1"}))).unwrap()
}

/// Returns the `cancel` of the job of `node` in the run `r1`.
fn cancel(node: &str) -> Command {
    let key = job_key(
        &runs::RunId("r1".to_owned()),
        &Name(node.to_owned()),
        &root_tag(),
    );
    Command::Cancel { key }
}

/// Returns the emission `e-1` of `pack` on `packed`, of two boxes.
fn packed() -> Occurrence {
    emitted("pack", "e-1", "packed", json!({"boxes": 2}))
}

/// Holds that `occurrence` changes nothing in the run of `state`: the step gives the same state, so it takes no id, and asks for no command.
#[track_caller]
fn changes_nothing(graph: &check::Graph, state: &State, occurrence: &Occurrence, case: &str) {
    let stepped = step(graph, Some(state), occurrence).unwrap();
    assert_eq!(&stepped.state, state, "{case}: {occurrence:?}");
    assert_eq!(stepped.commands, [], "{case}: {occurrence:?}");
}

/// A mounted process starts as an effect does: its configuration is worked out and kept, its job opens, and the step asks `run` for attempt 1 (machine §5.2).
///
/// Scenario: a run of `packing` starts with the order `o1`.
///
/// Expected behavior:
/// - the step asks one `run`, for attempt 1 of the job of `pack`'s firing, of `shop.pack@1`, given `{"order_id": "o1"}`, with no secret, the manifest's 60 seconds, and not before the step's instant;
/// - the run stays open, with `pack` running and that job open, which keeps the configuration.
#[test]
fn a_mounted_process_starts_with_one_attempt_at_its_work() {
    let begun = begun(&packing(&[], &[]));
    let job = job_key(
        &runs::RunId("r1".to_owned()),
        &Name("pack".to_owned()),
        &root_tag(),
    );
    let config = json!({"order_id": "o1"}).as_object().cloned().unwrap();
    let first = Attempt {
        key: attempt_key(&job, std::num::NonZeroU32::MIN),
        job: job.clone(),
        attempt: std::num::NonZeroU32::MIN,
        node: Name("pack".to_owned()),
        tag: root_tag(),
        kind: graphs::KindName("shop.pack".to_owned()),
        version: graphs::KindVersion("1".to_owned()),
        config: config.clone(),
        secrets: Vec::new(),
        timeout_seconds: std::num::NonZeroU32::new(60).unwrap(),
        not_before: now(),
    };
    assert_eq!(begun.commands, [Command::Run(first)]);
    assert_eq!(begun.state.status, Status::Running);
    assert_eq!(reached(&begun.state, "pack"), &Reached::Running);
    assert_eq!(begun.state.jobs.len(), 1);
    assert_eq!(begun.state.jobs[&job].config, config);
}

/// A template in the configuration of a mounted process is printed as its firing starts, as in an effect's, and what it prints is held to the kind's `config` before any work is asked for (document §4, machine §5.2, types §2.5).
///
/// Scenario: a start and `pack`, whose kind takes at `order_id` a template of a text of 8 characters at most, and whose node writes `no. {{ input.order }}` there; a run is started with the order `o12`, and one with `o1234`.
///
/// Expected behavior:
/// - the first asks `run` once, given `{"order_id": "no. o12"}`, and the job that it opens keeps the same configuration;
/// - the second asks for no work: `pack` closes on `failed` with `config.violated`, whose `details` say that `/order_id` is a text of 8 characters at most.
#[test]
fn a_mounted_process_s_template_is_printed_and_held_to_its_configuration() {
    let mut manifest = pack();
    manifest["config"]["properties"]["order_id"] =
        json!({"type": "string", "maxLength": 8, "x-takes": "template"});
    let document = json!({
        "kinegraph": 1,
        "name": "packing",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "pack", "kind": "shop.pack@1", "with": {"order_id": "no. {{ input.order }}"}}
        ],
        "edges": [{"from": "start", "to": "pack"}]
    });
    let graph = graph_beside(&document, &[manifest]);
    let begun = |order: &str| step(&graph, None, &started("start", json!({"order": order})));

    let passed = begun("o12").unwrap();
    let printed = json!({"order_id": "no. o12"});
    let given: Vec<_> = (asked(&passed).into_iter())
        .map(|attempt| json!(attempt.config))
        .collect();
    let kept: Vec<_> = (passed.state.jobs.values())
        .map(|job| json!(job.config))
        .collect();
    assert_eq!((given, kept), (vec![printed.clone()], vec![printed]));

    let refused = begun("o1234").unwrap();
    assert_eq!(asked(&refused), Vec::<&Attempt>::new());
    assert_eq!(reached(&refused.state, "pack"), &succeeded(&["failed"]));
    let error = &refused.state.tokens[1].payload;
    assert_eq!(
        (&error["type"], &error["details"]),
        (
            &json!("config.violated"),
            &json!({"at": "/order_id", "expected": "text of at most 8 characters", "found": "string"})
        )
    );
}

/// Returns the state of a run in which the firing of `pack` has reached `phase`, with its graph, beside a wait `w` that keeps the run open: `pack` after `w` for a pending one, after a port of a switch that is not made active for a skipped one, after a transform that fails for an upstream-failed one, and after the start for a running one, which `packed` closed on `packed`, or a failure of its attempt on `failed`, where `phase` says so.
fn at_phase(phase: &str) -> (check::Graph, State) {
    let wait = json!({"id": "w", "kind": "wait@1", "with": {"duration_seconds": 60}});
    let to_wait = json!({"from": "start", "to": "w"});
    let choice = json!({"id": "s", "kind": "switch@1", "with": {"mode": "first_match", "cases": [
        {"port": "never", "when": {"$expr": "false"}}
    ]}});
    let failing =
        json!({"id": "f", "kind": "transform@1", "with": {"value": {"$expr": "$number(\"x\")"}}});
    let to = |node: &str| json!({"from": "start", "to": node});
    let graph = match phase {
        "pending" => packing_after(json!({"from": "w", "to": "pack"}), &[wait], &[to_wait]),
        "skipped" => packing_after(
            json!({"from": "s", "port": "never", "to": "pack"}),
            &[wait, choice],
            &[to_wait, to("s")],
        ),
        "upstream_failed" => packing_after(
            json!({"from": "f", "to": "pack"}),
            &[wait, failing],
            &[to_wait, to("f")],
        ),
        _ => packing(&[wait], &[to_wait]),
    };
    let state = begun(&graph).state;
    let settled = match phase {
        "closed on packed" => packed(),
        "closed on failed" => attempt_settled_as("pack", 1, Settled::Nothing),
        _ => return (graph, state),
    };
    let state = step(&graph, Some(&state), &settled).unwrap().state;
    (graph, state)
}

/// Returns the token of `pack` on `port`, which holds `payload`, with the id `id`.
fn token(id: TokenId, port: &str, payload: Value) -> Token {
    Token {
        id,
        node: Name("pack".to_owned()),
        port: Name(port.to_owned()),
        tag: root_tag(),
        payload,
    }
}

/// Only an open firing takes what its work does: an emission closes it on its port, an emission whose payload does not pass and an attempt that settles close it on `failed`, and at every other phase each changes nothing (machine §5.3, §5.4, §5.9, law 5).
///
/// Scenario: a run, kept open by a wait, in which `pack` is running, pending, skipped or upstream-failed, or closed on `packed` or on `failed`; at each, `pack` emits two boxes on `packed`, and a text, which does not pass; its attempt 1 settles with nothing, with a `shop.busy` that may be tried again, and with an `attempt.lost` that the engine made; its attempt 2, which nothing asked for, settles with nothing; and the start is applied again.
///
/// Expected behavior:
/// - of a running `pack`, each emission and each settlement of attempt 1 ends the firing as succeeded, with one port active, by one token: `packed` with the two boxes, and `failed` with an error of the type `emission.violated`, `closing.missing`, `shop.busy` and `attempt.lost`;
/// - the token has the arrival's id where an emission made it, and the firing's where the machine did;
/// - the job is open no more, the occurrence's id is taken, and the step asks `cancel` for the job after an emission, and for nothing after a settlement;
/// - everything else changes nothing, and asks for nothing.
#[test]
fn an_open_firing_alone_takes_what_its_work_does() {
    let settled = |number, settled| attempt_settled_as("pack", number, settled);
    let busy = Settlement::Failure(failure("shop.busy", &Value::Null, Again::May));
    let lost = runs::Made::new(failure("attempt.lost", &Value::Null, Again::May)).unwrap();
    // Each occurrence, with the port and the error's type that it closes a running firing on.
    let occurrences = [
        (packed(), Some(("packed", None))),
        (
            emitted("pack", "e-1", "packed", json!("two")),
            Some(("failed", Some("emission.violated"))),
        ),
        (
            settled(1, Settled::Nothing),
            Some(("failed", Some("closing.missing"))),
        ),
        (
            settled(1, Settled::Given(busy)),
            Some(("failed", Some("shop.busy"))),
        ),
        (
            settled(1, Settled::Made(lost)),
            Some(("failed", Some("attempt.lost"))),
        ),
        (settled(2, Settled::Nothing), None),
        (started("start", json!({"order": "o2"})), None),
    ];
    for phase in [
        "pending",
        "running",
        "skipped",
        "upstream_failed",
        "closed on packed",
        "closed on failed",
    ] {
        let (graph, state) = at_phase(phase);
        for (occurrence, closes) in &occurrences {
            let Some((port, error)) = closes.filter(|_| phase == "running") else {
                changes_nothing(&graph, &state, occurrence, phase);
                continue;
            };
            let stepped = step(&graph, Some(&state), occurrence).unwrap();
            assert_eq!(reached(&stepped.state, "pack"), &succeeded(&[port]));
            assert!(stepped.state.jobs.is_empty(), "{occurrence:?}");
            let (id, taken, commands) = match occurrence {
                Occurrence::Emitted(emitted) => (
                    TokenId::Arrival(emitted.id.clone()),
                    Taken::Arrival {
                        id: emitted.id.clone(),
                    },
                    vec![cancel("pack")],
                ),
                Occurrence::AttemptSettled { key, settlement: _ } => (
                    TokenId::Firing,
                    Taken::AttemptSettled { key: key.clone() },
                    vec![],
                ),
                Occurrence::Started(_)
                | Occurrence::TimerFired { key: _ }
                | Occurrence::Message(_) => {
                    panic!("{occurrence:?} closes nothing")
                }
            };
            assert!(stepped.state.taken.contains(&taken), "{occurrence:?}");
            assert_eq!(stepped.commands, commands, "{occurrence:?}");
            let made = &stepped.state.tokens[state.tokens.len()];
            let payload = match error {
                None => json!({"boxes": 2}),
                Some(error) => {
                    assert_eq!(made.payload["type"], error, "{occurrence:?}");
                    made.payload.clone()
                }
            };
            assert_eq!(made, &token(id, port, payload));
        }
    }
}

/// Each refusal of law 5 that a run of a mounted process can meet leaves the emission untaken, and is asked before its payload is judged: an emission whose payload does not pass, which would close an open firing on `failed`, changes nothing where another refusal applies too.
///
/// Scenario: an emission of `pack` with a payload that passes, and one with a payload that does not, each: once the run has ended; once `pack`'s firing is closed, while the run goes on; of a node that the run does not have, of `w`, a wait, which is no mounted process, and of `pack` under a tag that no firing has; on a port that the kind does not state; and, with `pack` open again in another run, with an id that an emission of another mounted process took.
///
/// Expected behavior:
/// - none changes anything, and none asks for a command.
#[test]
fn each_refusal_of_an_emission_is_asked_before_its_payload_is_judged() {
    let ended = {
        let graph = packing(&[], &[]);
        let state = begun(&graph).state;
        let state = step(&graph, Some(&state), &packed()).unwrap().state;
        assert_eq!(state.status, Status::Completed);
        (graph, state)
    };
    let open = at_phase("running");
    let other = json!({"id": "other", "kind": "shop.pack@1"});
    let graph = packing(&[other], &[json!({"from": "start", "to": "other"})]);
    let state = begun(&graph).state;
    let first = emitted("other", "e-2", "packed", json!({"boxes": 1}));
    let taken = (
        graph.clone(),
        step(&graph, Some(&state), &first).unwrap().state,
    );
    let of = |node: &str, port: &str, tag: Tag| Emitted {
        id: ArrivalId("e-2".to_owned()),
        firing: runs::Firing {
            tag,
            ..firing(node)
        },
        port: Name(port.to_owned()),
        payload: Value::Null,
    };
    let root = root_tag;
    let no_tag = Tag(r#"["pick",1]"#.to_owned());
    let cases = [
        ("the run has ended", &ended, of("pack", "packed", root())),
        (
            "the firing is closed",
            &at_phase("closed on packed"),
            of("pack", "packed", root()),
        ),
        ("no such node", &open, of("nowhere", "packed", root())),
        (
            "a node whose work emits nothing",
            &open,
            of("w", "packed", root()),
        ),
        ("no such tag", &open, of("pack", "packed", no_tag)),
        ("no such port", &open, of("pack", "main", root())),
        ("the id was taken", &taken, of("pack", "packed", root())),
    ];
    for (case, (graph, state), emission) in cases {
        for payload in [json!({"boxes": 2}), json!("two")] {
            let emission = Occurrence::Emitted(Emitted {
                payload,
                ..emission.clone()
            });
            changes_nothing(graph, state, &emission, case);
        }
    }
}

/// An emission that is refused takes no id, so the same id is judged afresh where it arrives again; once an emission is taken, its id is, and nothing that has it changes anything (law 4, machine §2).
///
/// Scenario: `pack` and `other`, two mounted processes, are open. An emission `e-1` of `pack` arrives on a port that the kind does not state; the same id arrives on `packed`, with two boxes; and then it arrives of `other`.
///
/// Expected behavior:
/// - the first changes nothing, and the id is not among what was taken;
/// - the second closes `pack` on `packed`, and the id is taken;
/// - the third changes nothing: `other` is open.
#[test]
fn an_emission_that_is_refused_leaves_its_id_to_the_next() {
    let other = json!({"id": "other", "kind": "shop.pack@1"});
    let graph = packing(&[other], &[json!({"from": "start", "to": "other"})]);
    let state = begun(&graph).state;
    let refused = emitted("pack", "e-1", "main", json!({"boxes": 2}));
    changes_nothing(&graph, &state, &refused, "no such port");

    let closed = step(&graph, Some(&state), &packed()).unwrap();
    assert_eq!(reached(&closed.state, "pack"), &succeeded(&["packed"]));
    let id = ArrivalId("e-1".to_owned());
    assert!(closed.state.taken.contains(&Taken::Arrival { id }));

    let again = emitted("other", "e-1", "packed", json!({"boxes": 1}));
    changes_nothing(&graph, &closed.state, &again, "the id was taken");
    assert_eq!(reached(&closed.state, "other"), &Reached::Running);
}

/// The step that takes a closing emission asks `cancel` for the firing's job first, then what the nodes that the closing makes ready ask for, in the document's order, and `finish` last (machine §6).
///
/// Scenario: `packing` with a wait `rest` and a mounted process `other` after `pack` on `packed`, `rest` written first: `pack` closes on `packed`; the timer of `rest` fires; and `other` closes, which ends the run.
///
/// Expected behavior:
/// - the first closing asks `cancel` for `pack`'s job, then `set_timer` for `rest`, then `run` for `other`;
/// - the last asks `cancel` for `other`'s job, then `finish` for a run that completed.
#[test]
fn a_closing_asks_cancel_before_what_it_makes_ready() {
    let on_packed = |to: &str| json!({"from": "pack", "port": "packed", "to": to});
    let graph = packing(
        &[
            json!({"id": "rest", "kind": "wait@1", "with": {"duration_seconds": 60}}),
            json!({"id": "other", "kind": "shop.pack@1"}),
        ],
        &[on_packed("rest"), on_packed("other")],
    );
    let state = begun(&graph).state;
    let closed = step(&graph, Some(&state), &packed()).unwrap();
    let [first, second, third] = closed.commands.as_slice() else {
        panic!("three commands, not {:?}", closed.commands);
    };
    assert_eq!(first, &cancel("pack"));
    assert!(matches!(second, Command::SetTimer { key, at: _ } if *key == wait_timer("rest")));
    assert_eq!(third, &Command::Run(asked(&closed)[0].clone()));
    assert_eq!(asked(&closed)[0].node.0, "other");

    let fired = Occurrence::TimerFired {
        key: wait_timer("rest"),
    };
    let state = step(&graph, Some(&closed.state), &fired).unwrap().state;
    let last = emitted("other", "e-2", "lost", json!({}));
    let last = step(&graph, Some(&state), &last).unwrap();
    assert_eq!(last.commands.len(), 2);
    assert_eq!(last.commands[0], cancel("other"));
    assert!(matches!(ended(&last), Some(Ended::Completed { output: _ })));
    assert!(matches!(
        last.commands[1],
        Command::Finish { key: _, ended: _ }
    ));
}

/// A run whose mounted process closed goes on from a snapshot as it does from its start (law 2).
///
/// Scenario: a run of `packing` starts and `pack` closes on `packed`; the state after the start and the one after the closing are each written as JSON and read back, and the emission is applied to the first.
///
/// Expected behavior:
/// - each is read back as it was;
/// - the step from the snapshot is the step from the state.
#[test]
fn a_run_goes_on_from_a_snapshot_with_a_mounted_process_open() {
    let graph = packing(&[], &[]);
    let open = begun(&graph).state;
    let closed = step(&graph, Some(&open), &packed()).unwrap();
    let [snapshot, after] = [&open, &closed.state].map(|state| {
        serde_json::from_str::<State>(&serde_json::to_string(state).unwrap()).unwrap()
    });
    assert_eq!((&snapshot, &after), (&open, &closed.state));
    assert_eq!(step(&graph, Some(&snapshot), &packed()).unwrap(), closed);
}
