// SPDX-License-Identifier: Apache-2.0
//! Items 3 to 5 of scenario §6, read together: what a scenario names, held to its checked graph, in the order of the scenario's fields (§1). `trigger` comes first, and `trigger_not_named` stands where it would; then `stand_ins`, by their nodes' ids compared byte by byte; then `expect`, its `tokens` before its `receipts`, each list in its order, and within an entry its fields in theirs. An event and the arrivals are held to nothing here: the start judges the event, and the run each arrival (§3).

use check::Graph;
use graphs::Name;
use machine::{NoTrigger, triggered};
use pointer::Pointer;
use rehearsals::{Expect, Scenario, Unfit};

use super::{Fault, stand_ins};

/// Returns the trigger that the scenario's run starts from, where nothing that the scenario names is unfit; else each thing that items 3 to 5 find, at least one, in the page's order.
///
/// # Errors
///
/// The fault that a stand-in meets ([`stand_ins::unfit`]).
pub(super) fn held(scenario: &Scenario, graph: &Graph) -> Result<Result<Name, Vec<Unfit>>, Fault> {
    // Item 3: the trigger that the machine starts the run from, or the reason of the case in which it finds none.
    let trigger = match triggered(graph, scenario.trigger.as_ref()) {
        Ok((_, node, _)) => Ok(node.id().clone()),
        Err(NoTrigger::NotOfTheGraph) => Err(Unfit::UnknownTrigger {
            at: Pointer::root().key("trigger"),
        }),
        Err(NoTrigger::NoneOfSeveral) => Err(Unfit::TriggerNotNamed {
            at: Pointer::root(),
        }),
    };
    let mut reasons: Vec<Unfit> = trigger.as_ref().err().cloned().into_iter().collect();
    if let Some(stand_ins) = &scenario.stand_ins {
        reasons.extend(stand_ins::unfit(stand_ins, graph)?);
    }
    if let Some(expect) = &scenario.expect {
        reasons.extend(expected(expect, graph));
    }
    Ok(match trigger {
        Ok(trigger) if reasons.is_empty() => Ok(trigger),
        Ok(_) | Err(_) => Err(reasons),
    })
}

/// Returns what item 5 finds of `expect`: of each expected token, a node that the graph does not have, or else a port that its node does not have; and of each expected receipt, its edge, since a checked graph has no message edge.
fn expected(expect: &Expect, graph: &Graph) -> Vec<Unfit> {
    let tokens = Pointer::root().key("expect").key("tokens");
    let receipts = Pointer::root().key("expect").key("receipts");
    let unfit_tokens = (expect.tokens.iter().flatten().enumerate()).filter_map(|(index, token)| {
        let at = tokens.index(index);
        match graph.node(&token.node) {
            None => Some(Unfit::UnknownNode { at: at.key("node") }),
            Some(node) => (token.port.as_ref())
                .filter(|port| !node.ports().contains(port))
                .map(|_| Unfit::UnknownPort { at: at.key("port") }),
        }
    });
    // The check refuses a message edge, so a checked graph has none, and no receipt's edge is the graph's; `a_message_edge_is_refused_as_not_checked_and_an_empty_list_is_taken` holds that of the check. A receipt's edge is held to the graph's message edges with the change that checks one.
    let unfit_receipts =
        (expect.receipts.iter().flatten().enumerate()).map(|(index, _)| Unfit::UnknownEdge {
            at: receipts.index(index).key("edge"),
        });
    unfit_tokens.chain(unfit_receipts).collect()
}
