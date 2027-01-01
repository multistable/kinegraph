// SPDX-License-Identifier: Apache-2.0
//! Law L12, and laws L3 and L4 of messages, over the generated cases of [`cases`](super::cases): under which tags the nodes of a run fire, and what a message that a receive does not admit leaves.

use std::cell::RefCell;
use std::collections::BTreeSet;

use check::Shape;
use proptest::test_runner::{Config as ProptestConfig, TestRunner};
use proptest::{prop_assert, prop_assert_eq};
use runs::state::TokenId;
use runs::{Firing, JudgedMessage, MessageReply, Occurrence, State, Tag};

use super::cases::{cases, steps};
use crate::messages::tag;

/// Law L12: a node of a region fires only under tags that the region's port made, under each of them once, and a node of the root region only under the root tag; and a token carries a tag that its port made, or else its firing's tag.
///
/// Scenario: 256 generated cases, two in three of whose documents have one receive or two, whose regions overlap where a node reads both; the state after each step, beside the regions worked out from the document's edges.
///
/// Expected behavior:
/// - the run's firings are those of each node of the root region under the root tag, and those of each node of a receive's region under the tag of each token of that receive, and no other: so each has all its firings from the step that makes the tag;
/// - a token of a receive has the id of the message that made it, and the tag that it makes; every other token has the tag of a firing of its node;
/// - over the cases, a node fired under two tags, and under tags of two receives.
#[test]
fn a_node_fires_under_the_tags_of_its_region_and_no_other() {
    let seen = RefCell::new(BTreeSet::new());
    TestRunner::default()
        .run(&cases(), |case| {
            for (_, stepped) in steps(&case.graph, &case.occurrences, None) {
                let state = &stepped.state;
                let fired: BTreeSet<Firing> = state.firings.keys().cloned().collect();
                prop_assert_eq!(&fired, &case.regions.firings(state));
                for token in &state.tokens {
                    match &token.id {
                        TokenId::Arrival(id) if case.regions.of.contains_key(&token.node.0) => {
                            prop_assert_eq!(&token.tag, &tag(&token.node.0, &id.0));
                        }
                        TokenId::Arrival(_) | TokenId::Firing => {
                            let of = Firing {
                                node: token.node.clone(),
                                tag: token.tag.clone(),
                            };
                            prop_assert!(fired.contains(&of));
                        }
                    }
                }
                note_overlaps(state, &mut seen.borrow_mut());
            }
            Ok(())
        })
        .unwrap();
    for outcome in ["under two tags", "under the tags of two receives"] {
        assert!(seen.borrow().contains(outcome), "{outcome}");
    }
}

/// Adds to `seen` whether a node of the run of `state` fired under two tags, and whether under the tags of two receives.
fn note_overlaps(state: &State, seen: &mut BTreeSet<&'static str>) {
    let receive = |tag: &Tag| {
        let made: serde_json::Value = serde_json::from_str(&tag.0).unwrap();
        made[0].as_str().map(str::to_owned)
    };
    let mut firings = state.firings.keys().peekable();
    while let Some(firing) = firings.next() {
        // The firings stand in the order of their nodes, so two of one node stand one after the other.
        let Some(next) = firings.peek().filter(|next| next.node == firing.node) else {
            continue;
        };
        seen.insert("under two tags");
        if receive(&next.tag) != receive(&firing.tag) {
            seen.insert("under the tags of two receives");
        }
    }
}

/// Law L4 of messages: a message that no receive admits adds its verdict to the state and nothing else, so a duplicate leaves every firing, every token, every taken id and each receive's count as it was, and asks for no command; one that arrives after the run's end changes nothing at all; and one that is admitted adds one token, one taken id and one to its receive's count, and never more than the receive's cap.
///
/// Scenario: 1,024 generated cases, in whose runs messages of three ids, which the emissions share, arrive for receives with a cap of 1, of 2 or of its default, and for no receive, with payloads that pass and that do not.
///
/// Expected behavior:
/// - the step of every other occurrence gives no reply;
/// - each message that is refused gives the state that it was applied to with its verdict after the others, or that state alone where it is `run_ended`, and asks for no command;
/// - each that is admitted adds one token, which holds its payload, and each receive's count is that of its tokens, which is at most its cap;
/// - over the cases, each of the seven verdicts was given, and a duplicate had the id of a message that a receive admitted, and another the id of an emission.
#[test]
fn a_duplicate_message_adds_its_verdict_alone() {
    let seen = RefCell::new(BTreeSet::new());
    // The tally needs verdicts that only some cases reach, so this law runs over four times the cases of the others.
    TestRunner::new(ProptestConfig::with_cases(1_024))
        .run(&cases(), |case| {
            let all = steps(&case.graph, &case.occurrences, None);
            for ((before, stepped), (occurrence, _)) in all.iter().zip(&case.occurrences) {
                let (Some(before), Occurrence::Message(message)) = (before, occurrence) else {
                    prop_assert_eq!(&stepped.message, &None);
                    continue;
                };
                let reply = stepped.message.clone().unwrap();
                let mut expected = before.clone();
                seen.borrow_mut().insert(format!("{:?}", reply.verdict()));
                if reply != MessageReply::RunEnded {
                    expected.messages.push(JudgedMessage {
                        id: message.id.clone(),
                        verdict: reply.verdict(),
                    });
                }
                if reply == MessageReply::Duplicate {
                    let id = TokenId::Arrival(message.id.clone());
                    let first = before.tokens.iter().find(|token| token.id == id);
                    let of_a_message =
                        first.is_some_and(|token| case.regions.of.contains_key(&token.node.0));
                    seen.borrow_mut().insert(
                        if of_a_message {
                            "Duplicate of a message"
                        } else {
                            "Duplicate of an emission"
                        }
                        .to_owned(),
                    );
                }
                if reply != MessageReply::Admitted {
                    prop_assert_eq!(&stepped.state, &expected);
                    prop_assert!(stepped.commands.is_empty());
                    continue;
                }
                let after = &stepped.state;
                prop_assert_eq!(&after.messages, &expected.messages);
                prop_assert_eq!(after.taken.len(), before.taken.len() + 1);
                let token = &after.tokens[before.tokens.len()];
                prop_assert_eq!(&token.id, &TokenId::Arrival(message.id.clone()));
                prop_assert_eq!(&token.payload, &message.payload);
                for node in case.graph.nodes() {
                    let Shape::Receive(receive) = node.shape() else {
                        continue;
                    };
                    let tokens = (after.tokens.iter()).filter(|token| token.node == *node.id());
                    let admitted = after.admitted.get(receive.name());
                    let admitted = admitted.map_or(0, |count| count.get());
                    prop_assert_eq!(u32::try_from(tokens.count()).unwrap(), admitted);
                    prop_assert!(admitted <= receive.cap().get());
                }
            }
            Ok(())
        })
        .unwrap();
    assert_eq!(
        seen.into_inner(),
        BTreeSet::from(
            [
                "RunEnded",
                "NoReceive",
                "Violated",
                "Duplicate",
                "Duplicate of a message",
                "Duplicate of an emission",
                "Taken",
                "Full",
                "Admitted"
            ]
            .map(str::to_owned)
        )
    );
}
