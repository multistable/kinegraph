// SPDX-License-Identifier: Apache-2.0
//! Item 4 of scenario §6: each stand-in, held to its node (scenario §2), in the order of the nodes' ids compared byte by byte.

use std::collections::BTreeMap;

use check::{Effect, Graph, Shape};
use graphs::Name;
use machine::entered;
use pointer::Pointer;
use rehearsals::{Answer, StandIn, Unfit};

use super::{Fault, failure};

/// Returns what item 4 finds of `stand_ins`, by node in the order of their ids: a node that the graph does not have; one that takes no stand-in; a stand-in of another shape than its node's; and of an effect's answers, in their order, an `output` that is past a value's bound or does not pass the schema of `main`, or an `error` that its node cannot fail with or that says of another attempt what its type's row does not.
///
/// A node either takes no stand-in, the machine doing its work itself, or, of a receive, none being done; or is an effect, whose work settles once and for which `emits` is of another shape; or is a mounted process's, whose stand-in is not read here, of whatever shape: this build's rehearsal carries out no such work, and names the node as what it does not carry out ([`Uncarried::Mounted`](crate::Uncarried::Mounted)), or as the machine refuses it, whose port does not close ([`NotCarriedOut`](machine::NotCarriedOut)).
///
/// # Errors
///
/// The fault that an `error` meets ([`failure::refused`]).
pub(super) fn unfit(
    stand_ins: &BTreeMap<Name, StandIn>,
    graph: &Graph,
) -> Result<Vec<Unfit>, Fault> {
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
            (
                Shape::Trigger(_)
                | Shape::Transform(_)
                | Shape::Choice(_)
                | Shape::Wait(_)
                | Shape::Receive(_),
                _,
            ) => {
                reasons.push(Unfit::StandInNotTaken { at });
            }
            (Shape::Mounted(_), _) => {}
            (Shape::Effect(_), StandIn::Emits { emits: _ }) => {
                reasons.push(Unfit::StandInOfAnotherShape { at });
            }
            (Shape::Effect(effect), StandIn::Answer(answer)) => {
                reasons.extend(answered(effect, answer, &at)?);
            }
            (Shape::Effect(effect), StandIn::Attempts { attempts }) => {
                let attempts_at = at.key("attempts");
                for (index, answer) in attempts.iter().enumerate() {
                    reasons.extend(answered(effect, answer, &attempts_at.index(index))?);
                }
            }
        }
    }
    Ok(reasons)
}

/// Returns what item 4 finds of `answer`, an answer at `at` for an attempt at `effect`'s work: an `output` past a value's bound or that does not pass the schema of `main`, with its violation counted from the output (bounds §1, types §2.2), judged as the run judges a result, or an `error` that an attempt of the node cannot fail with, or that says of another attempt what its type's row does not (scenario §2, errors §5).
///
/// # Errors
///
/// The fault that an `error` meets ([`failure::refused`]).
fn answered(effect: &Effect, answer: &Answer, at: &Pointer) -> Result<Option<Unfit>, Fault> {
    match answer {
        Answer::Output { output } => Ok(entered(Some(effect.main_validator()), output).map(
            |violation| Unfit::PayloadRefused {
                at: at.key("output"),
                violation,
            },
        )),
        Answer::Error { error } => failure::refused(effect, error, at.key("error")),
    }
}
