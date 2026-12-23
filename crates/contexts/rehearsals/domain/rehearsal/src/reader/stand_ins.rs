// SPDX-License-Identifier: Apache-2.0
//! Item 4 of scenario §6: each stand-in, held to its node (scenario §2), in the order of the nodes' ids compared byte by byte.

use std::collections::BTreeMap;

use check::{Effect, Graph, Shape};
use graphs::Name;
use machine::violated;
use pointer::Pointer;
use rehearsals::{Answer, StandIn, Unfit};

use super::failure;

/// Returns what item 4 finds of `stand_ins`, by node in the order of their ids: a node that the graph does not have; one that takes no stand-in; a stand-in of another shape than its node's; and of an effect's answers, in their order, an `output` that does not pass the schema of `main`, or an `error` that its node cannot fail with.
///
/// The check carries out triggers, transforms, switches, waits and effects, so a checked graph's node either takes no stand-in, the machine doing its work itself, or settles once. `emits` is a stand-in of another shape for each node that takes one, and no emission is held to its node's ports until a node that stays open is checked.
pub(super) fn unfit(stand_ins: &BTreeMap<Name, StandIn>, graph: &Graph) -> Vec<Unfit> {
    let stand_ins_at = Pointer::root().key("stand_ins");
    let mut reasons = Vec::new();
    // A map of `Name` is ordered as its texts are, byte by byte.
    for (id, stand_in) in stand_ins {
        let at = stand_ins_at.key(&id.0);
        let Some(node) = graph.node(id) else {
            reasons.push(Unfit::UnknownNode { at });
            continue;
        };
        match (node.shape(), stand_in) {
            (Shape::Trigger(_) | Shape::Transform(_) | Shape::Choice(_) | Shape::Wait(_), _) => {
                reasons.push(Unfit::StandInNotTaken { at });
            }
            (Shape::Effect(_), StandIn::Emits { emits: _ }) => {
                reasons.push(Unfit::StandInOfAnotherShape { at });
            }
            (Shape::Effect(effect), StandIn::Answer(answer)) => {
                reasons.extend(answered(effect, answer, &at));
            }
            (Shape::Effect(effect), StandIn::Attempts { attempts }) => {
                let attempts_at = at.key("attempts");
                reasons.extend((attempts.iter().enumerate()).filter_map(|(index, answer)| {
                    answered(effect, answer, &attempts_at.index(index))
                }));
            }
        }
    }
    reasons
}

/// Returns what item 4 finds of `answer`, an answer at `at` for an attempt at `effect`'s work: an `output` that does not pass the schema of `main`, with its violation counted from the output (types §2.2), or an `error` that an attempt of the node cannot fail with (errors §5).
fn answered(effect: &Effect, answer: &Answer, at: &Pointer) -> Option<Unfit> {
    match answer {
        Answer::Output { output } => {
            violated(effect.main_validator(), output).map(|violation| Unfit::PayloadRefused {
                at: at.key("output"),
                violation,
            })
        }
        Answer::Error { error } => failure::refused(effect, error, at.key("error")),
    }
}
