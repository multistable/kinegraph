// SPDX-License-Identifier: Apache-2.0
//! How a start is judged (starts §2): of the five steps by whose order a start is settled, the three that this build gives, each over the checked graph and what the start carries, and nothing else.
//!
//! Step 1, a key that the start carries already, is answered by what holds the runs' keys before the judging is asked, so it is not here. Step 4, a key that a trigger works out, comes with the first trigger that works one out: no trigger of this build does. Of step 2, "no workflow of that name is live in the space" is a store's question, since the judging is handed a graph, and every trigger that passes the check takes a start by name, so neither is judged here.
//!
//! A trigger's `input_mapping` that reads a source other than `event` is refused by `apply` of the `started`, whole, as not carried out (document §7, item 14). One that gives no value for it, as `input.x` alone does, is refused here first, at `input`, with no violation, since the check does not judge what a mapping reads yet: the judging refuses what the mapping gives, not what it reads, and a start of such a graph never reaches `apply`.
//!
//! A schema that the validator cannot read refuses its step with no violation, since the event or the input cannot be judged against it. A checked graph gives no `event_schema` and no `input_schema` that the validator cannot read, since the check refuses one, so this is never met.

use access::Space;
use check::{Graph, Node, Shape, Trigger};
use graphs::Name;
use runs::{Occurrence, RunId, StartRefusal, StartStep};
use serde_json::Value;

use crate::values::configuration::configuration_position;
use crate::values::reading::mapping_sources;
use crate::values::resolve;
use crate::violation::held;

/// Judges the start of a run of `graph` (starts §2), and returns the `started` occurrence that it becomes, or the refusal of the step that refused it. A start carries the run's id `run`, its `space`, the trigger that it names, or none, and its `event`, as it was delivered. The steps come in the page's order, and the first that refuses answers:
///
/// - **`workflow`**: the start names a node that is not one of the graph's triggers, or names none where the graph has more than one trigger (starts §1); where it names none and the graph has one, it starts from that one.
/// - **`event`**: the event does not pass the trigger's `event_schema`, with the violation of the first keyword that it does not meet, in the validator's order (types §2.5). A trigger that states none takes any event.
/// - **`input`**: the trigger's `input_mapping`, worked out over `{event}` alone (document §5), fails as it runs or gives no value (types §2.4, T6), with no violation; or the input does not pass the graph's `input_schema`, with its violation. With no mapping, the event is the input.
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
) -> Result<Occurrence, StartRefusal> {
    let refused = |step: StartStep, violation| StartRefusal { step, violation };
    let (place, node, taken) =
        triggered(graph, trigger).ok_or_else(|| refused(StartStep::Workflow, None))?;
    if let Some(schema) = taken.event_schema() {
        let passed = held(schema, &event).map_err(|_| refused(StartStep::Event, None))?;
        if let Some(violation) = passed {
            return Err(refused(StartStep::Event, Some(violation)));
        }
    }
    let input = match taken.input_mapping() {
        None => event.clone(),
        Some(mapping) => {
            let at = configuration_position(place, "input_mapping");
            resolve(mapping, &at, &mapping_sources(&event))
                .ok()
                .flatten()
                .ok_or_else(|| refused(StartStep::Input, None))?
        }
    };
    if let Some(schema) = graph.input_schema() {
        let passed = held(schema, &input).map_err(|_| refused(StartStep::Input, None))?;
        if let Some(violation) = passed {
            return Err(refused(StartStep::Input, Some(violation)));
        }
    }
    Ok(Occurrence::Started {
        run,
        trigger: node.id().clone(),
        event,
        input,
        space,
    })
}

/// Returns the trigger that a start that names `named` starts from, with its node and its place in the document's `nodes`: the trigger of that id, or, where it names none, the graph's one trigger; none where `named` is no trigger's id, or where it names none and the graph has more than one trigger, or none.
fn triggered<'g>(graph: &'g Graph, named: Option<&Name>) -> Option<(usize, &'g Node, &'g Trigger)> {
    let mut triggers =
        (graph.nodes().iter().enumerate()).filter_map(|(place, node)| match node.shape() {
            Shape::Trigger(trigger) => Some((place, node, trigger)),
            Shape::Transform(_) | Shape::Choice(_) | Shape::Wait(_) | Shape::Effect(_) => None,
        });
    let Some(named) = named else {
        let only = triggers.next()?;
        return triggers.next().is_none().then_some(only);
    };
    triggers.find(|(_, node, _)| node.id() == named)
}
