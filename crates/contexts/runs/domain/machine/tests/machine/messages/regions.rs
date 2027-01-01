// SPDX-License-Identifier: Apache-2.0
//! What fires under the tag of an admitted message (foundations §2.1, machine §5.8): each node of the receive's region, once for each message; when it fires, by what its join reads under the tag; and what its expressions read there.

use std::collections::BTreeSet;

use graphs::Name;
use kinegraph_machine::{job_key, root_tag};
use runs::{Attempt, Command, Occurrence, Reached, RunId, State};
use serde_json::{Value, json};

use super::{
    after, asking, begun, due, emitted_by, message, paying, reached_under, refunded, settled_under,
    tag,
};
use crate::effects::{refund, runs as asked};
use crate::settlements::{Again, settlement};
use crate::{graph, graph_beside, step, succeeded, wait_timer, wait_timer_under};

/// Returns the `timer_fired` of the wait `hold`.
fn held() -> Occurrence {
    Occurrence::TimerFired {
        key: wait_timer("hold"),
    }
}

/// Returns the nodes that have a firing under `tag` in the run of `state`.
fn firing_under<'s>(state: &'s State, tag: &runs::Tag) -> BTreeSet<&'s str> {
    (state.firings.keys())
        .filter(|firing| firing.tag == *tag)
        .map(|firing| firing.node.0.as_str())
        .collect()
}

/// Returns what `attempt` is of: its node, its tag, and the order and the cents that it refunds.
fn refunding(attempt: &Attempt) -> (&str, &runs::Tag, &Value, &Value) {
    let given = |key: &str| attempt.config.get(key).unwrap_or(&Value::Null);
    (
        attempt.node.0.as_str(),
        &attempt.tag,
        given("order_id"),
        given("cents"),
    )
}

/// The nodes that a receive's region holds have no firing at the start, and nor has the receive; an admitted message gives each of them one, under its own tag, and none under the root tag (foundations §2.1, §2.5).
///
/// Scenario: a run of `paying` starts: a start and a wait, and a receive before a transform, an effect and a transform. A message `m1` arrives, and then `m2`.
///
/// Expected behavior:
/// - after the start, the firings are those of `start` and `hold`, under the root tag;
/// - after `m1`, those of `told`, `paid` and `done` stand beside them under `m1`'s tag, and after `m2` those of the three under `m2`'s as well;
/// - the receive `asked` has none, and the root tag has the two that it had.
#[test]
fn each_node_of_a_region_fires_under_the_tag_of_each_message_alone() {
    let graph = paying(&[], &[]);
    let start = begun(&graph).state;
    let region = BTreeSet::from(["told", "paid", "done"]);
    let root = BTreeSet::from(["start", "hold"]);
    assert_eq!(firing_under(&start, &root_tag()), root);
    assert_eq!(start.firings.len(), 2);

    let first = after(&graph, &start, &[asking("m1", "o1", 5)]);
    assert_eq!(firing_under(&first, &tag("asked", "m1")), region);
    assert_eq!(first.firings.len(), 5);

    let second = after(&graph, &first, &[asking("m2", "o2", 7)]);
    assert_eq!(firing_under(&second, &tag("asked", "m1")), region);
    assert_eq!(firing_under(&second, &tag("asked", "m2")), region);
    assert_eq!(firing_under(&second, &root_tag()), root);
    assert_eq!(second.firings.len(), 8);
}

/// What follows a receive fires in the step that admits the message as far as it can, and reads the message; two messages have two jobs, whose keys differ by their tags, and each goes on alone (machine §4, §5.8, types §2.2 rule 4).
///
/// Scenario: in a run of `paying` a message `m1` of the order `o1` and 5 cents arrives, and then `m2` of `o2` and 7. The job of `m2` settles first, with the refund `x2`, and then that of `m1`, with `x1`.
///
/// Expected behavior:
/// - each message's step asks one `run`: of `paid` under the message's own tag, with its own order and its own cents, which `told` read of it; under the key of the job of that firing, and the two keys differ;
/// - after `x2`, `done` has emitted `x2` under `m2`'s tag, and under `m1`'s it is pending and `paid` runs;
/// - after `x1`, it has emitted `x1` under `m1`'s tag as well.
#[test]
fn two_messages_fire_a_region_twice_each_with_its_own_payload_and_its_own_job() {
    let graph = paying(&[], &[]);
    let (first, second) = (tag("asked", "m1"), tag("asked", "m2"));
    let one = step(&graph, Some(&begun(&graph).state), &asking("m1", "o1", 5)).unwrap();
    let two = step(&graph, Some(&one.state), &asking("m2", "o2", 7)).unwrap();
    let run = RunId("r1".to_owned());
    for (step, tag, order, cents) in [(&one, &first, "o1", 5), (&two, &second, "o2", 7)] {
        let attempts = asked(step);
        let [attempt] = attempts.as_slice() else {
            panic!("one attempt, not {attempts:?}");
        };
        assert_eq!(
            refunding(attempt),
            ("paid", tag, &json!(order), &json!(cents))
        );
        assert_eq!(attempt.job, job_key(&run, &Name("paid".to_owned()), tag));
        assert_eq!(step.commands.len(), 1);
    }
    assert_ne!(asked(&one)[0].job, asked(&two)[0].job);

    let state = after(
        &graph,
        &two.state,
        &[settled_under("paid", &second, refunded("x2"))],
    );
    assert_eq!(
        emitted_by(&state, "done"),
        [(second.clone(), json!({"value": "x2"}))]
    );
    assert_eq!(
        reached_under(&state, "paid", &first),
        Some(&Reached::Running)
    );
    assert_eq!(
        reached_under(&state, "done", &first),
        Some(&Reached::Pending)
    );
    let state = after(
        &graph,
        &state,
        &[settled_under("paid", &first, refunded("x1"))],
    );
    assert_eq!(
        emitted_by(&state, "done"),
        [
            (second, json!({"value": "x2"})),
            (first, json!({"value": "x1"}))
        ]
    );
}

/// A node of a region that also follows a node of the root region reads that node's one firing under every tag (foundations §2.1): it fires with the message where that firing had settled, and waits for it where it had not.
///
/// Scenario: beside `paying`, `noted`, a transform of 1, follows the start, and `after_hold`, a transform of 2, follows the wait; in the region, `both` follows the receive and `noted`, and `later` the receive and `after_hold`, each a transform that adds the message's cents to what the other gave. Two messages arrive, and then the wait's timer fires; and a third message arrives in a run whose timer fired after the first.
///
/// Expected behavior:
/// - `both` has emitted 6 and 8 as the messages arrive, while `later` is pending under each tag;
/// - as the timer fires, `later` emits 7 and 9, each under its own message's tag, in the messages' order;
/// - with the third message, which arrives once `after_hold` has emitted, both fire in its step.
#[test]
fn a_node_of_a_region_reads_the_root_region_s_firing_under_each_tag() {
    let sum = |node: &str| json!({"value": {"$expr": format!("steps.asked.output.cents + steps.{node}.output.value")}});
    let graph = paying(
        &[
            json!({"id": "noted", "kind": "transform@1", "with": {"value": 1}}),
            json!({"id": "after_hold", "kind": "transform@1", "with": {"value": 2}}),
            json!({"id": "both", "kind": "transform@1", "join": "all_success", "with": sum("noted")}),
            json!({"id": "later", "kind": "transform@1", "join": "all_success", "with": sum("after_hold")}),
        ],
        &[
            json!({"from": "start", "to": "noted"}),
            json!({"from": "hold", "to": "after_hold"}),
            json!({"from": "asked", "to": "both"}),
            json!({"from": "noted", "to": "both"}),
            json!({"from": "asked", "to": "later"}),
            json!({"from": "after_hold", "to": "later"}),
        ],
    );
    let (first, second, third) = (tag("asked", "m1"), tag("asked", "m2"), tag("asked", "m3"));
    let start = begun(&graph).state;
    let one = after(&graph, &start, &[asking("m1", "o1", 5)]);
    let two = after(&graph, &one, &[asking("m2", "o2", 7)]);
    let value = |value: u32| json!({"value": value});
    assert_eq!(
        emitted_by(&two, "both"),
        [(first.clone(), value(6)), (second.clone(), value(8))]
    );
    for tag in [&first, &second] {
        assert_eq!(reached_under(&two, "later", tag), Some(&Reached::Pending));
    }

    let fired = after(&graph, &two, &[held()]);
    assert_eq!(
        emitted_by(&fired, "later"),
        [(first.clone(), value(7)), (second, value(9))]
    );

    let late = after(&graph, &one, &[held(), asking("m3", "o3", 10)]);
    assert_eq!(
        emitted_by(&late, "both"),
        [(first.clone(), value(6)), (third.clone(), value(11))]
    );
    assert_eq!(
        emitted_by(&late, "later"),
        [(first, value(7)), (third, value(12))]
    );
}

/// A node that a trigger and a receive reach is of the receive's region: it fires for each message and never at the start (foundations §2.1); and under a tag that another receive's message made, an edge from the first is not taken.
///
/// Scenario: `told` follows the start, a receive `asked` and a receive `other`, by `any_success`, and emits what each of the three gave: whether the start succeeded, and the payloads of the two; a wait holds the run open. The run starts, and a message arrives for each receive.
///
/// Expected behavior:
/// - at the start, `told` has no firing;
/// - under each message's tag it succeeds and reads the start and that message alone.
#[test]
fn a_node_that_a_trigger_and_two_receives_reach_fires_for_each_message() {
    let graph = graph(&json!({
        "kinegraph": 1,
        "name": "reached",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "hold", "kind": "wait@1", "with": {"duration_seconds": 60}},
            {"id": "asked", "kind": "receive@1", "with": {"name": "nudge"}},
            {"id": "other", "kind": "receive@1", "with": {"name": "ping"}},
            {"id": "told", "kind": "transform@1", "join": "any_success", "with": {"value": {
                "started": {"$expr": "steps.start.successful"},
                "asked": {"$expr": "steps.asked.output"},
                "other": {"$expr": "steps.other.output"}
            }}}
        ],
        "edges": [
            {"from": "start", "to": "hold"},
            {"from": "start", "to": "told"},
            {"from": "asked", "to": "told"},
            {"from": "other", "to": "told"}
        ]
    }));
    let start = begun(&graph).state;
    assert!(!start.firings.keys().any(|firing| firing.node.0 == "told"));
    let state = after(
        &graph,
        &start,
        &[
            message("m1", "ping", json!("p")),
            message("m2", "nudge", json!("n")),
        ],
    );
    assert_eq!(
        emitted_by(&state, "told"),
        [
            (
                tag("other", "m1"),
                json!({"value": {"started": true, "other": "p"}})
            ),
            (
                tag("asked", "m2"),
                json!({"value": {"started": true, "asked": "n"}})
            ),
        ]
    );
}

/// Under a tag, a node of another region alone is read by nothing, and no join waits for it (foundations §2.1).
///
/// Scenario: `one` follows a receive `asked`, and `two` a receive `other`; `told` follows both by `all_done`, and a wait holds the run open; a message arrives for `asked`.
///
/// Expected behavior:
/// - under the message's tag `told` has succeeded, and read of the two `one` alone.
#[test]
fn a_join_waits_for_no_node_of_another_region_alone() {
    let graph = graph(&json!({
        "kinegraph": 1,
        "name": "apart",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "hold", "kind": "wait@1", "with": {"duration_seconds": 60}},
            {"id": "asked", "kind": "receive@1", "with": {"name": "nudge"}},
            {"id": "other", "kind": "receive@1", "with": {"name": "ping"}},
            {"id": "one", "kind": "transform@1", "with": {"value": 1}},
            {"id": "two", "kind": "transform@1", "with": {"value": 2}},
            {"id": "told", "kind": "transform@1", "join": "all_done", "with": {"value": {
                "one": {"$expr": "steps.one.output.value"},
                "two": {"$expr": "steps.two.output.value"}
            }}}
        ],
        "edges": [
            {"from": "start", "to": "hold"},
            {"from": "asked", "to": "one"},
            {"from": "other", "to": "two"},
            {"from": "one", "to": "told"},
            {"from": "two", "to": "told"}
        ]
    }));
    let nudge = message("m1", "nudge", json!(1));
    let state = after(&graph, &begun(&graph).state, &[nudge]);
    assert_eq!(
        emitted_by(&state, "told"),
        [(tag("asked", "m1"), json!({"value": {"one": 1}}))]
    );
}

/// Under the tag of its message, a receive's source holds what it emitted, and says of no phase that it settled so, since a receive has no firing (foundations §2.5, document §4).
///
/// Scenario: `told`, after a receive, emits the source `steps.asked` field by field; and a message that holds 3 arrives.
///
/// Expected behavior:
/// - `output` is 3; `successful`, `skipped` and `upstream_failed` are false; and `error` is null.
#[test]
fn the_source_of_a_receive_holds_its_message_and_no_phase() {
    let graph = graph(&json!({
        "kinegraph": 1,
        "name": "read",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "hold", "kind": "wait@1", "with": {"duration_seconds": 60}},
            {"id": "asked", "kind": "receive@1", "with": {"name": "nudge"}},
            {"id": "told", "kind": "transform@1", "with": {"value": {
                "output": {"$expr": "steps.asked.output"},
                "successful": {"$expr": "steps.asked.successful"},
                "skipped": {"$expr": "steps.asked.skipped"},
                "upstream_failed": {"$expr": "steps.asked.upstream_failed"},
                "error": {"$expr": "steps.asked.error"}
            }}}
        ],
        "edges": [{"from": "start", "to": "hold"}, {"from": "asked", "to": "told"}]
    }));
    let state = after(
        &graph,
        &begun(&graph).state,
        &[message("m1", "nudge", json!(3))],
    );
    assert_eq!(
        emitted_by(&state, "told"),
        [(
            tag("asked", "m1"),
            json!({"value": {
                "output": 3,
                "successful": false,
                "skipped": false,
                "upstream_failed": false,
                "error": null
            }})
        )]
    );
}

/// A node of a region whose join cannot be met under a tag settles there in the step that admits the message, where what it reads of the root region had settled so (foundations §2.2, §2.3).
///
/// Scenario: a run in which `failing`, an effect after the start whose node says `on_error: continue`, has failed, and `never`, a transform on a port that a choice did not take, is skipped, takes a message; `after_failed` follows the receive and `failing`, and `after_skipped` the receive and `never`.
///
/// Expected behavior:
/// - under the message's tag, `after_failed` is `upstream_failed` and `after_skipped` is `skipped`, in the step of the message, which asks for nothing of them.
#[test]
fn a_firing_under_a_tag_settles_as_the_message_arrives_where_its_join_cannot_be_met() {
    let graph = paying(
        &[
            json!({"id": "failing", "kind": "shop.refund@1", "on_error": "continue", "retry": {"attempts": 1}, "with": {"order_id": "o0"}}),
            json!({"id": "chose", "kind": "switch@1", "with": {"cases": [{"port": "yes", "when": {"op": "exists", "subject": "input.none"}}]}}),
            json!({"id": "never", "kind": "transform@1", "with": {"value": 1}}),
            json!({"id": "after_failed", "kind": "transform@1", "join": "all_success", "with": {"value": 1}}),
            json!({"id": "after_skipped", "kind": "transform@1", "join": "all_success", "with": {"value": 1}}),
        ],
        &[
            json!({"from": "start", "to": "failing"}),
            json!({"from": "start", "to": "chose"}),
            json!({"from": "chose", "port": "yes", "to": "never"}),
            json!({"from": "asked", "to": "after_failed"}),
            json!({"from": "failing", "to": "after_failed"}),
            json!({"from": "asked", "to": "after_skipped"}),
            json!({"from": "never", "to": "after_skipped"}),
        ],
    );
    let failure = settlement("shop.busy", &Value::Null, Again::May);
    let state = after(
        &graph,
        &begun(&graph).state,
        &[settled_under("failing", &root_tag(), failure)],
    );
    let stepped = step(&graph, Some(&state), &asking("m1", "o1", 5)).unwrap();
    let tag = tag("asked", "m1");
    assert_eq!(
        reached_under(&stepped.state, "after_failed", &tag),
        Some(&Reached::UpstreamFailed)
    );
    assert_eq!(
        reached_under(&stepped.state, "after_skipped", &tag),
        Some(&Reached::Skipped)
    );
    assert_eq!(asked(&stepped).len(), 1);
    assert_eq!(
        reached_under(&stepped.state, "told", &tag),
        Some(&succeeded(&["main"]))
    );
}

/// A step that starts work under several tags asks for that of the root tag first, and then for that of each other tag, by the receive that first took a message and then in the order of its messages; under one tag, in the document's order (foundations §2.4, machine §6).
///
/// Scenario: `last`, `rooted` and `one` are effects after a wait: `rooted` alone in the root region, `one` after the receive `first` as well, and `last` after the receive `second` as well, before them in the document. Messages arrive for `second`, `first` and `second` again, and `also`, an effect that stands before `last` and after `second` and the wait, waits too; and then the wait's timer fires.
///
/// Expected behavior:
/// - the step asks for `rooted` under the root tag; for `also` and `last` under the tag of the first message for `second`, and then under that of its second; and then for `one` under the tag of the message for `first`.
#[test]
fn work_under_several_tags_is_asked_for_by_the_order_of_the_tags() {
    let effect = |id: &str| json!({"id": id, "kind": "shop.refund@1", "with": {"order_id": id}});
    let joined = |id: &str| {
        let mut node = effect(id);
        node["join"] = json!("all_success");
        node
    };
    let edge = |from: &str, to: &str| json!({"from": from, "to": to});
    let document = json!({
        "kinegraph": 1,
        "name": "ordered",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "first", "kind": "receive@1", "with": {"name": "first"}},
            {"id": "second", "kind": "receive@1", "with": {"name": "second"}},
            joined("also"),
            joined("last"),
            joined("one"),
            effect("rooted"),
            {"id": "hold", "kind": "wait@1", "with": {"duration_seconds": 60}}
        ],
        "edges": [
            edge("start", "hold"),
            edge("hold", "rooted"),
            edge("hold", "one"),
            edge("first", "one"),
            edge("hold", "last"),
            edge("second", "last"),
            edge("hold", "also"),
            edge("second", "also")
        ]
    });
    let graph = graph_beside(&document, &[refund()]);
    let state = after(
        &graph,
        &begun(&graph).state,
        &[
            message("s1", "second", json!(null)),
            message("f1", "first", json!(null)),
            message("s2", "second", json!(null)),
        ],
    );
    let stepped = step(&graph, Some(&state), &held()).unwrap();
    let asked: Vec<_> = (asked(&stepped).into_iter())
        .map(|attempt| (attempt.node.0.as_str(), attempt.tag.clone()))
        .collect();
    let (one, two) = (tag("second", "s1"), tag("second", "s2"));
    assert_eq!(
        asked,
        [
            ("rooted", root_tag()),
            ("also", one.clone()),
            ("last", one),
            ("also", two.clone()),
            ("last", two),
            ("one", tag("first", "f1")),
        ]
    );
    assert_eq!(stepped.commands.len(), 6);
}

/// A wait in a region sets a timer under each message's tag, which fires for that tag alone (machine §4, §5.5).
///
/// Scenario: in a run whose region is a wait of a minute, `pause`, and a transform `done` after it, two messages arrive, and the timer of the second fires.
///
/// Expected behavior:
/// - each message's step asks for one timer, a minute after it, and the two keys differ;
/// - `done` succeeds under the second message's tag and is pending under the first's.
#[test]
fn a_wait_in_a_region_has_a_timer_under_each_tag() {
    let graph = graph(&json!({
        "kinegraph": 1,
        "name": "pausing",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "hold", "kind": "wait@1", "with": {"duration_seconds": 60}},
            {"id": "asked", "kind": "receive@1", "with": {"name": "nudge"}},
            {"id": "pause", "kind": "wait@1", "with": {"duration_seconds": 60}},
            {"id": "done", "kind": "transform@1", "with": {"value": 1}}
        ],
        "edges": [
            {"from": "start", "to": "hold"},
            {"from": "asked", "to": "pause"},
            {"from": "pause", "to": "done"}
        ]
    }));
    let one = step(
        &graph,
        Some(&begun(&graph).state),
        &message("m1", "nudge", json!(1)),
    )
    .unwrap();
    let two = step(&graph, Some(&one.state), &message("m2", "nudge", json!(2))).unwrap();
    let timer = |id: &str| wait_timer_under("pause", &tag("asked", id));
    let set = |id: &str| Command::SetTimer {
        key: timer(id),
        at: due(),
    };
    assert_eq!(one.commands, [set("m1")]);
    assert_eq!(two.commands, [set("m2")]);
    assert_ne!(timer("m1"), timer("m2"));
    let state = after(
        &graph,
        &two.state,
        &[Occurrence::TimerFired { key: timer("m2") }],
    );
    assert_eq!(
        reached_under(&state, "done", &tag("asked", "m2")),
        Some(&succeeded(&["main"]))
    );
    assert_eq!(
        reached_under(&state, "done", &tag("asked", "m1")),
        Some(&Reached::Pending)
    );
}
