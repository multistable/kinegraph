// SPDX-License-Identifier: Apache-2.0
//! The seven verdicts of a message (foundations §2.5), each the first that applies: what the step gives back, and what the run's state is after it, which takes the next message alike where it was written and read back.

use std::num::NonZeroU32;

use graphs::Name;
use runs::state::TokenId;
use runs::{
    ArrivalId, JudgedMessage, Message, MessageReply, Occurrence, State, Status, Taken, Token,
    Violation,
};
use serde_json::{Map, Value, json};

use super::{after, asking, begun, message, paying, tag};
use crate::mounted::pack;
use crate::{attempt_settled_as, emitted, graph, graph_beside, step, wait_timer};

/// Returns the graph of a start; a wait of a minute, `hold`, after it; a receive `asked`, named `nudge`, which admits two messages, each an object whose `cents` is an integer; and a receive `finally`, named `once`, which takes one, of any payload.
fn receiving() -> check::Graph {
    graph(&json!({
        "kinegraph": 1,
        "name": "receiving",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "hold", "kind": "wait@1", "with": {"duration_seconds": 60}},
            {"id": "asked", "kind": "receive@1", "with": {"name": "nudge", "cap": 2, "data_schema": {
                "type": "object",
                "properties": {"cents": {"type": "integer"}},
                "required": ["cents"]
            }}},
            {"id": "finally", "kind": "receive@1", "with": {"name": "once", "cap": 1}}
        ],
        "edges": [{"from": "start", "to": "hold"}]
    }))
}

/// Returns the message that `occurrence` is.
fn arrived(occurrence: &Occurrence) -> &Message {
    let Occurrence::Message(message) = occurrence else {
        panic!("a message, not {occurrence:?}");
    };
    message
}

/// Returns `state` with the verdict of `reply` on the message `id` after those that it holds, and nothing else changed: the state after a message that is refused.
fn with_verdict(state: &State, id: &ArrivalId, reply: &MessageReply) -> State {
    let mut state = state.clone();
    state.messages.push(JudgedMessage {
        id: id.clone(),
        verdict: reply.verdict(),
    });
    state
}

/// Returns `state` as `message`, which the receive at `node` admitted as its `count`th, leaves it: with its verdict, its id taken, the receive's count, and its token on the receive's `main`, under the tag that it makes. No node follows a receive of [`receiving`], so no firing starts.
fn admitting(state: &State, message: &Message, node: &str, receive: &str, count: u32) -> State {
    let mut state = with_verdict(state, &message.id, &MessageReply::Admitted);
    let id = message.id.clone();
    state.taken.insert(Taken::Arrival { id: id.clone() });
    let count = NonZeroU32::new(count).unwrap();
    state.admitted.insert(Name(receive.to_owned()), count);
    state.tokens.push(Token {
        tag: tag(node, &id.0),
        id: TokenId::Arrival(id),
        node: Name(node.to_owned()),
        port: Name("main".to_owned()),
        payload: message.payload.clone(),
    });
    state
}

/// The runs that the table's messages arrive for: one that has started and took no message; one of which `nudge` admitted `m1`; one of which it admitted `m1` and `m2`, its cap; one of which `once` took `o1`, its one; and one that has ended.
struct Runs {
    fresh: State,
    asked: State,
    at_its_cap: State,
    taken: State,
    ended: State,
}

/// Returns the runs of `graph`, that of [`receiving`], that the table's messages arrive for.
fn runs(graph: &check::Graph) -> Runs {
    let fresh = begun(graph).state;
    let nudge = |id| message(id, "nudge", json!({"cents": 1}));
    let asked = after(graph, &fresh, &[nudge("m1")]);
    let fired = Occurrence::TimerFired {
        key: wait_timer("hold"),
    };
    Runs {
        at_its_cap: after(graph, &asked, &[nudge("m2")]),
        taken: after(graph, &fresh, &[message("o1", "once", json!(1))]),
        ended: after(graph, &asked, &[fired]),
        asked,
        fresh,
    }
}

/// The verdict of a payload of `nudge` whose `cents` is a text.
fn violated() -> MessageReply {
    MessageReply::Violated {
        violation: Violation {
            at: "/cents".parse().unwrap(),
            expected: "an integer".to_owned(),
            found: runs::Found::String,
        },
    }
}

/// Returns the messages that are refused, each with what it is, the run that it arrives for and the verdict that it is given.
fn refused(runs: &Runs) -> [(&'static str, &State, Occurrence, MessageReply); 12] {
    let past = Value::String("a".repeat(1_048_575));
    let (good, bad) = (json!({"cents": 5}), json!({"cents": "ten"}));
    [
        (
            "after the end",
            &runs.ended,
            message("m9", "nudge", good.clone()),
            MessageReply::RunEnded,
        ),
        (
            "for no receive, after the end",
            &runs.ended,
            message("m9", "nowhere", good.clone()),
            MessageReply::RunEnded,
        ),
        (
            "for no receive",
            &runs.fresh,
            message("m9", "nowhere", good.clone()),
            MessageReply::NoReceive,
        ),
        (
            "for no receive, past the bound",
            &runs.fresh,
            message("m9", "nowhere", past),
            MessageReply::NoReceive,
        ),
        (
            "by the node's id, which is not the receive's name",
            &runs.fresh,
            message("m9", "asked", good.clone()),
            MessageReply::NoReceive,
        ),
        (
            "a payload that does not pass",
            &runs.fresh,
            message("m9", "nudge", bad.clone()),
            violated(),
        ),
        (
            "a payload that does not pass, of a taken id",
            &runs.asked,
            message("m1", "nudge", bad),
            violated(),
        ),
        (
            "a taken id",
            &runs.asked,
            message("m1", "nudge", good.clone()),
            MessageReply::Duplicate,
        ),
        (
            "a taken id, at the receive that took one",
            &runs.taken,
            message("o1", "once", good.clone()),
            MessageReply::Duplicate,
        ),
        (
            "a taken id, at the cap",
            &runs.at_its_cap,
            message("m1", "nudge", good.clone()),
            MessageReply::Duplicate,
        ),
        (
            "a second at a receive that takes one",
            &runs.taken,
            message("o2", "once", good.clone()),
            MessageReply::Taken,
        ),
        (
            "a third at a receive that admits two",
            &runs.at_its_cap,
            message("m3", "nudge", good),
            MessageReply::Full,
        ),
    ]
}

/// A message is given the first of the seven verdicts that applies, in the order of foundations §2.5, and the step gives it back, with the violation of one that is violated; a message that is refused adds its verdict to the run's state and nothing else, a duplicate too, and one of a run that has ended changes nothing at all (law L4, machine §1).
///
/// Scenario: messages arrive, one at a time, for five runs of a start, a wait, a receive `nudge` that admits two and a receive `once` that takes one: a run that took none, one that admitted `m1`, one at the cap of `nudge`, one whose `once` was taken by `o1`, and one that ended after `m1`. Of each pair of verdicts that stand one after the other, one message is given to which both apply, but `taken` and `full`, of which a receive's cap gives one alone: a message for no receive after the run's end; one for no receive whose payload is past a value's bound; one whose payload does not pass and whose id was taken; one whose id was taken, at a receive that takes one and at one at its cap; and one at a receive at its cap, whose id was not taken.
///
/// Expected behavior:
/// - each is given the first of the two;
/// - after `run_ended` the state is the one before it; after each other that refuses, that state with the verdict after those that it holds;
/// - neither asks for a command.
#[test]
fn a_refused_message_gets_the_first_verdict_that_applies_and_adds_it_alone() {
    let graph = receiving();
    let runs = runs(&graph);
    assert_ne!(runs.ended.status, Status::Running);
    for (case, state, occurrence, expected) in refused(&runs) {
        let stepped = step(&graph, Some(state), &occurrence).unwrap();
        assert_eq!(stepped.message, Some(expected.clone()), "{case}");
        let after = if expected == MessageReply::RunEnded {
            state.clone()
        } else {
            with_verdict(state, &arrived(&occurrence).id, &expected)
        };
        assert_eq!(stepped.state, after, "{case}");
        assert_eq!(stepped.commands, [], "{case}");
    }
}

/// A message that a receive admits takes its id, counts at its own receive, and is a token on the receive's `main`, with its payload as it came and its id, under a tag of the node, the port and the token's id (foundations §2.5, machine §4, §5.8).
///
/// Scenario: `m1` arrives for `nudge` in a run that took no message, and `m2` in one that admitted `m1`; and `n1` arrives for `once` in a run at the cap of `nudge`.
///
/// Expected behavior:
/// - each is given `admitted`, and asks for no command, since no node follows the receive;
/// - the state after it is the one before it with its verdict, its id among the taken, its receive's count, 1, 2 and 1, and its token.
#[test]
fn an_admitted_message_is_a_token_under_a_tag_of_its_own() {
    let graph = receiving();
    let runs = runs(&graph);
    let cents = json!({"cents": 5, "note": null});
    for (state, occurrence, node, receive, count) in [
        (
            &runs.fresh,
            message("m1", "nudge", cents.clone()),
            "asked",
            "nudge",
            1,
        ),
        (
            &runs.asked,
            message("m2", "nudge", cents.clone()),
            "asked",
            "nudge",
            2,
        ),
        (
            &runs.at_its_cap,
            message("n1", "once", cents),
            "finally",
            "once",
            1,
        ),
    ] {
        let stepped = step(&graph, Some(state), &occurrence).unwrap();
        assert_eq!(stepped.message, Some(MessageReply::Admitted));
        assert_eq!(
            stepped.state,
            admitting(state, arrived(&occurrence), node, receive, count)
        );
        assert_eq!(stepped.commands, []);
    }
}

/// Only an admitted message takes its id: one that was refused may be sent again under its id, and is then judged afresh (foundations §2.5).
///
/// Scenario: `m1` arrives for `nudge` with a payload that does not pass, then for no receive, and then for `nudge` with one that passes.
///
/// Expected behavior:
/// - the third is admitted, and the state holds the three verdicts in that order: `violated`, `no_receive`, `admitted`.
#[test]
fn a_message_that_was_refused_may_be_sent_again_under_its_id() {
    let graph = receiving();
    let state = after(
        &graph,
        &begun(&graph).state,
        &[
            message("m1", "nudge", json!({"cents": "ten"})),
            message("m1", "nowhere", json!({"cents": 5})),
            message("m1", "nudge", json!({"cents": 5})),
        ],
    );
    let verdicts: Vec<_> = (state.messages.iter())
        .map(|message| (message.id.0.as_str(), message.verdict))
        .collect();
    assert_eq!(
        verdicts,
        [
            ("m1", runs::MessageVerdict::Violated),
            ("m1", runs::MessageVerdict::NoReceive),
            ("m1", runs::MessageVerdict::Admitted),
        ]
    );
}

/// One set of ids serves every arrival of a run: a message with the id of an emission that was taken is a duplicate, and an emission with the id of a message that a receive admitted changes nothing (foundations §2.5, law L4).
///
/// Scenario: a run of a start, a mounted process `pack` after it, a wait of a minute and a receive `nudge` starts. In one run, `pack` emits on `packed` under the id `a-1`, and a message `a-1` arrives; in another, the message arrives first, and then the emission.
///
/// Expected behavior:
/// - the first run's message is given `duplicate`, and adds that verdict alone;
/// - the second run's message is admitted, and the emission then gives the state that it was applied to, `pack` still at work.
#[test]
fn an_emission_and_a_message_share_one_set_of_ids() {
    let graph = graph_beside(
        &json!({
            "kinegraph": 1,
            "name": "packing",
            "nodes": [
                {"id": "start", "kind": "on_start@1"},
                {"id": "pack", "kind": "shop.pack@1", "with": {"order_id": {"$expr": "\"o1\""}}},
                {"id": "hold", "kind": "wait@1", "with": {"duration_seconds": 60}},
                {"id": "asked", "kind": "receive@1", "with": {"name": "nudge"}}
            ],
            "edges": [{"from": "start", "to": "pack"}, {"from": "start", "to": "hold"}]
        }),
        &[pack()],
    );
    let begun = begun(&graph).state;
    let emission = emitted("pack", "a-1", "packed", json!({"boxes": 2}));
    let message = message("a-1", "nudge", json!(null));

    let packed = after(&graph, &begun, std::slice::from_ref(&emission));
    let second = step(&graph, Some(&packed), &message).unwrap();
    assert_eq!(second.message, Some(MessageReply::Duplicate));
    assert_eq!(
        second.state,
        with_verdict(&packed, &arrived(&message).id, &MessageReply::Duplicate)
    );

    let asked = step(&graph, Some(&begun), &message).unwrap();
    assert_eq!(asked.message, Some(MessageReply::Admitted));
    let after = step(&graph, Some(&asked.state), &emission).unwrap();
    assert_eq!((&after.state, after.message), (&asked.state, None));
    let settled = attempt_settled_as("pack", 1, runs::Settled::Nothing);
    let closed = step(&graph, Some(&after.state), &settled).unwrap();
    assert_ne!(closed.state, after.state);
}

/// A run's state written between two messages and read back gives the second message's step as the state that was not written does, so a snapshot loses nothing of a message (law L2).
///
/// Scenario: a run of `paying` takes `m1`; its state is written as JSON and read back; and `m2` arrives, and then `m1` again, for each of the two states.
///
/// Expected behavior:
/// - what was read back is the state, and each step is the same from both.
#[test]
fn a_state_written_between_two_messages_takes_the_second_as_it_would_have() {
    let graph = paying(&[], &[]);
    let state = after(&graph, &begun(&graph).state, &[asking("m1", "o1", 5)]);
    let kept: State = serde_json::from_str(&serde_json::to_string(&state).unwrap()).unwrap();
    assert_eq!(kept, state);
    for occurrence in [asking("m2", "o2", 7), asking("m1", "o1", 5)] {
        assert_eq!(
            step(&graph, Some(&kept), &occurrence).unwrap(),
            step(&graph, Some(&state), &occurrence).unwrap()
        );
    }
    assert_eq!(
        state
            .jobs
            .values()
            .map(|job| &job.config)
            .collect::<Vec<_>>(),
        [&Map::from_iter([
            ("order_id".to_owned(), json!("o1")),
            ("cents".to_owned(), json!(5))
        ])]
    );
}
