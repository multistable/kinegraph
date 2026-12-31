// SPDX-License-Identifier: Apache-2.0
//! A scenario of the old format, field by field (converting §6), beside the converted document that it rehearses, of which the check says which trigger maps its event and what each node takes for a stand-in.
//!
//! The run starts from the trigger that the old scenario names, or from the document's first. Where that trigger makes the run's input from its event, no event is known that gives the old scenario's input, and it is not converted; otherwise the event is the input. What no row names stands under the name that it had, and is said to be left.

mod expect;
mod span;
mod stubs;
#[cfg(test)]
mod tests;

use cli_graphs::NodeWork;
use output::LeftWhat;

use self::expect::expect;
use self::span::after;
use self::stubs::stand_ins;
use crate::document::{each, object};
use crate::fields::{Fields, Made};
use crate::new::{New, Origin};
use crate::old::{Json, Old};
use crate::said::Said;

/// A node of the document that a scenario is converted beside: its id, with what a scenario says of it.
pub(crate) type Node = (String, NodeWork);

/// The fields of the old scenario that this format has none for, and that go.
const DROPPED: [&str; 2] = ["scaffold_notes", "protected"];

/// Returns the id of the trigger of `nodes`, those of the document that `old`, an old scenario, is converted beside, that the run starts from and that makes the run's input from its event by a mapping, where it does.
pub(crate) fn mapped<'n>(old: &Old, nodes: &'n [Node]) -> Option<&'n str> {
    let named = old.member("source").filter(|old| old.json != Json::Null);
    let mut triggers = triggers(nodes);
    let (id, maps) = match named {
        Some(named) => triggers.find(|(id, _)| named.text() == Some(id))?,
        None => triggers.next()?,
    };
    maps.then_some(id)
}

/// Returns the triggers of `nodes`, in their order, each as its id and whether it maps its event.
fn triggers(nodes: &[Node]) -> impl Iterator<Item = (&str, bool)> {
    nodes.iter().filter_map(|(id, work)| match work {
        NodeWork::Trigger { maps } => Some((id.as_str(), *maps)),
        NodeWork::Effect | NodeWork::Process | NodeWork::Call | NodeWork::Own => None,
    })
}

/// Returns the scenario that `old`, an old scenario, becomes beside the document at `document`, a path from the new scenario's folder, whose nodes are `nodes`, and says what goes with it.
pub(crate) fn converted(old: &Old, document: &str, nodes: &[Node], said: &mut Said) -> New {
    let mut top = Fields::of(old).unwrap_or_default();
    let mut made = Made::default();
    made.put("scenario", New::bare("1".to_owned(), Origin::NOTHING));
    made.stand_required("name", top.required("name"), said);
    made.stand("description", top.take("description"));
    made.put("document", New::text(document, Origin::NOTHING));
    made.stand("at", top.take("virtual_start_at"));
    if let Some(source) = top.take("source") {
        made.stand("trigger", Some(source));
    } else {
        let mut triggers = triggers(nodes);
        if let (Some((first, _)), Some(_)) = (triggers.next(), triggers.next()) {
            made.put("trigger", New::text(first, Origin::NOTHING));
        }
    }
    if let Some(input) = top.take("input") {
        made.put("event", event(input));
    }
    let unstubbed = top.take("on_unstubbed");
    let stubs = top.take("node_stubs");
    stand_ins(stubs, unstubbed, nodes, &mut made, said);
    let deliveries = top.take("deliveries");
    each("arrivals", deliveries, &mut made, said, arrival);
    if let Some(expectations) = top.take("expectations") {
        made.put("expect", expect(expectations, said));
    }
    if let Some(policy) = top.take("timer_policy") {
        match policy.text() {
            Some("auto") => {}
            Some("step") => said.changed(policy, output::ChangeWord::Dropped),
            Some(_) | None => made.leave("timer_policy", policy, LeftWhat::Value, said),
        }
    }
    for field in DROPPED {
        top.dropped(field, said);
    }
    made.leave_rest(top, said);
    made.object(Origin::of(old))
}

/// Returns the event that `input`, the run's input in the old scenario, is, as it stands but for a `data` that it states as `null`, which the old format took as a run with no data.
fn event(input: &Old) -> New {
    let Some(fields) = Fields::of(input) else {
        return New::stood(input);
    };
    let mut made = Made::default();
    for (name, held) in fields.rest() {
        if name != "data" || held.json != Json::Null {
            made.stand(name, Some(held));
        }
    }
    made.object(Origin::of(input))
}

/// Returns the arrival that `old`, a delivery of the old scenario, becomes: a message, whose payload is an empty object where the delivery states none, which the old one then sent.
fn arrival(old: &Old, said: &mut Said) -> New {
    object(old, said, |fields, made, said| {
        after(fields, made, said);
        let mut message = Made::default();
        message.stand_required("receive", fields.required("receive"), said);
        message.put(
            "payload",
            fields
                .take("payload")
                .map_or_else(|| New::object(Vec::new(), Origin::NOTHING), New::stood),
        );
        made.put("message", message.object(Origin::NOTHING));
    })
}
