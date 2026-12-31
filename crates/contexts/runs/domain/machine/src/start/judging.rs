// SPDX-License-Identifier: Apache-2.0
//! How a start is judged (starts §2): of the five steps by whose order a start is settled, the three that this build gives, each over the checked graph and what the start carries, and nothing else.
//!
//! Step 1, a key that the start carries already, is answered by what holds the runs' keys before the judging is asked, so it is not here. Step 4, a key that a trigger works out, comes with the first trigger that works one out: no trigger of this build does. Of step 2, "no workflow of that name is live in the space" is a store's question, since the judging is handed a graph, and every trigger that passes the check takes a start by name, so neither is judged here.
//!
//! A trigger's `input_mapping` reads `event` alone, and the check refuses one that reads another source (document §5, §7 item 14), so no start reaches the judging with one. A mapping that gives no value, as `event.none` does, is refused here, at `input`, with no violation: the judging refuses what the mapping gives.
//!
//! A refusal leaves its violation out at `workflow`, and at `input` where the mapping fails or gives no value; at `event`, and at `input` where the input is past a value's bound or does not pass `input_schema`, it carries the violation that [`entered`] describes, the bound's before the schema's, by the validator that the graph hands out (bounds §1, types §2.5).

use access::Space;
use check::{Graph, Node, Shape, Trigger, positions};
use graphs::Name;
use runs::{RunId, StartRefusal, StartStep, Started};
use serde_json::Value;

use crate::values::reading::mapping_sources;
use crate::values::resolve;
use crate::values::violation::entered;

/// Judges the start of a run of `graph` (starts §2), and returns the start that it becomes, which a `started` occurrence carries, or the refusal of the step that refused it. A start carries the run's id `run`, its `space`, the trigger that it names, or none, and its `event`, as it was delivered. The steps come in the page's order, and the first that refuses answers:
///
/// - **`workflow`**: the start names a node that is not one of the graph's triggers, or names none where the graph has more than one trigger (starts §1); where it names none and the graph has one, it starts from that one.
/// - **`event`**: the event is past a value's bound, or does not pass the trigger's `event_schema`, with the violation of the bound, or of the first keyword that it does not meet, in the validator's order (bounds §1, types §2.5). A trigger that states none takes any event within the bound.
/// - **`input`**: the trigger's `input_mapping`, worked out over `{event}` alone (document §5), fails as it runs or gives no value (types §2.4, T6), with no violation; or the input is past a value's bound, or does not pass the graph's `input_schema`, with its violation. With no mapping, the event is the input.
///
/// It reads nothing but its arguments: the same arguments give the same answer.
///
/// # Errors
///
/// Returns the [`StartRefusal`] of the first step that refuses the start.
pub fn judge_start(
    graph: &Graph,
    run: RunId,
    space: Space,
    trigger: Option<&Name>,
    event: Value,
) -> Result<Started, StartRefusal> {
    let refused = |step: StartStep, violation| StartRefusal { step, violation };
    let (place, node, taken) =
        triggered(graph, trigger).map_err(|_| refused(StartStep::Workflow, None))?;
    if let Some(violation) = entered(taken.event_validator(), &event) {
        return Err(refused(StartStep::Event, Some(violation)));
    }
    let input = match taken.input_mapping() {
        None => event.clone(),
        Some(mapping) => {
            let at = positions::field(place, "input_mapping");
            resolve(mapping, &at, &mapping_sources(&event))
                .ok()
                .flatten()
                .ok_or_else(|| refused(StartStep::Input, None))?
        }
    };
    if let Some(violation) = entered(graph.input_validator(), &input) {
        return Err(refused(StartStep::Input, Some(violation)));
    }
    Ok(Started {
        run,
        trigger: node.id().clone(),
        event,
        input,
        space,
    })
}

/// Why a start takes no trigger of its graph (starts §1): it names no trigger of the graph, or none where the graph has several. The check refuses a document with no trigger, so a checked graph has one or several, and there is no third case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoTrigger {
    /// The start names a node that is not one of the graph's triggers.
    NotOfTheGraph,
    /// The start names none, and the graph has several triggers.
    NoneOfSeveral,
}

/// Returns the trigger that a start that names `named` starts from, with its node and its place in the document's `nodes` (starts §1): the trigger of that id, or, where it names none, the graph's one trigger. It is the one place where that is decided, for [`judge_start`] and for every reader above the machine.
///
/// # Errors
///
/// [`NoTrigger::NotOfTheGraph`] where `named` is no trigger's id, and [`NoTrigger::NoneOfSeveral`] where it names none and the graph has several triggers.
pub fn triggered<'g>(
    graph: &'g Graph,
    named: Option<&Name>,
) -> Result<(usize, &'g Node, &'g Trigger), NoTrigger> {
    let mut triggers =
        (graph.nodes().iter().enumerate()).filter_map(|(place, node)| match node.shape() {
            Shape::Trigger(trigger) => Some((place, node, trigger)),
            Shape::Transform(_)
            | Shape::Choice(_)
            | Shape::Wait(_)
            | Shape::Effect(_)
            | Shape::Mounted(_)
            | Shape::Receive(_) => None,
        });
    match named {
        Some(named) => {
            (triggers.find(|(_, node, _)| node.id() == named)).ok_or(NoTrigger::NotOfTheGraph)
        }
        // The check refuses a document with no trigger, so a checked graph has one or several.
        None => match (triggers.next(), triggers.next()) {
            (Some(only), None) => Ok(only),
            (Some(_), Some(_)) | (None, _) => Err(NoTrigger::NoneOfSeveral),
        },
    }
}
