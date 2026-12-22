// SPDX-License-Identifier: Apache-2.0
//! Items 3 to 5 of scenario §6, read together: what a scenario names, held to its checked graph, in the order of the scenario's fields (§1). `trigger` comes first, and `no_trigger` stands where it would; then `stand_ins`, by their nodes' ids compared byte by byte; then `expect`, its `tokens` before its `receipts`, each list in its order, and within an entry its fields in theirs. An event and the arrivals are held to nothing here: the start judges the event, and the run each arrival (§3).

use check::Graph;
use graphs::Name;
use pointer::Pointer;
use rehearsals::{Expect, Scenario, Unfit};

use super::stand_ins;

/// Returns the trigger that the scenario's run starts from, where nothing that the scenario names is unfit; else each thing that items 3 to 5 find, at least one, in the page's order.
pub(super) fn held(scenario: &Scenario, graph: &Graph) -> Result<Name, Vec<Unfit>> {
    let trigger = named_trigger(scenario.trigger.as_ref(), graph);
    let mut reasons: Vec<Unfit> = trigger.as_ref().err().cloned().into_iter().collect();
    if let Some(stand_ins) = &scenario.stand_ins {
        reasons.extend(stand_ins::unfit(stand_ins, graph));
    }
    if let Some(expect) = &scenario.expect {
        reasons.extend(expected(expect, graph));
    }
    match trigger {
        Ok(trigger) if reasons.is_empty() => Ok(trigger),
        Ok(_) | Err(_) => Err(reasons),
    }
}

/// Returns the trigger that `named` names, where it is one of the graph's triggers, or the graph's one trigger where it names none; else item 3's reason: `unknown_trigger` at `/trigger`, or `no_trigger` at the scenario's root, where the graph has several.
fn named_trigger(named: Option<&Name>, graph: &Graph) -> Result<Name, Unfit> {
    let mut triggers = graph.triggers().map(check::Node::id);
    match named {
        Some(named) => (triggers.any(|trigger| trigger == named))
            .then(|| named.clone())
            .ok_or(Unfit::UnknownTrigger {
                at: Pointer::root().key("trigger"),
            }),
        // The check refuses a document with no trigger, so a checked graph has one or several.
        None => match (triggers.next(), triggers.next()) {
            (Some(only), None) => Ok(only.clone()),
            (Some(_), Some(_)) | (None, _) => Err(Unfit::NoTrigger {
                at: Pointer::root(),
            }),
        },
    }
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
