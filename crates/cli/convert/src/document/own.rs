// SPDX-License-Identifier: Apache-2.0
//! The own fields of an old node to whose type the page gives a kind and its fields (converting §3), each as its row of `kinds` says.

use output::{ChangeWord, LeftWhat};

use super::{Around, each, object};
use crate::fields::{Fields, Made};
use crate::guard::guard;
use crate::kinds::{Field, How, Need, Row};
use crate::new::{New, Origin};
use crate::old::{Json, Old};
use crate::said::Said;
use crate::value::{Takes, expression, value};

/// The model that an old `llm` took where it stated none.
const MODEL: &str = "claude-sonnet-4-6";

/// Adds to `with` the own fields of `node`, an old node with the row of its type, whose fields that are not taken are `fields`, whose id is `id`, and which has `around` it.
pub(super) fn own(
    (node, row): (&Old, &Row),
    fields: &mut Fields<'_>,
    (id, around): (Option<&str>, &Around<'_>),
    with: &mut Made,
    said: &mut Said,
) {
    for field in row.fields {
        let old = match field.need {
            Need::Required => fields.required(field.old),
            Need::Optional => fields.take(field.old),
        };
        match field.how {
            How::Choice => {
                said.changed(node, ChangeWord::ChoiceRewritten);
                choice(old, (id, around), with, said);
            }
            How::Arguments => with.put(field.new, arguments(old, said)),
            How::Model => with.put(
                field.new,
                old.map_or_else(
                    || New::text(MODEL, Origin::NOTHING),
                    |old| value(old, Takes::Other, said),
                ),
            ),
            How::Value(_)
            | How::Stands
            | How::Expression
            | How::Cases
            | How::Tolerated
            | How::Cap
            | How::Dropped => {
                if let Some(old) = old {
                    stated(field, old, with, said);
                }
            }
        }
    }
}

/// Adds to `with` what `old`, which an old node states as `field`, becomes, where a node that leaves it out states nothing for it either.
fn stated(field: &Field, old: &Old, with: &mut Made, said: &mut Said) {
    let new = field.new;
    if old.json == Json::Null {
        // A `null` that the old format is taken to have required a value in place of.
        with.leave(new, old, LeftWhat::Value, said);
        return;
    }
    match field.how {
        How::Value(takes) => with.put(new, value(old, takes, said)),
        How::Stands => with.stand(new, Some(old)),
        How::Expression => with.put(new, expression(old, said)),
        How::Cases => each(new, Some(old), with, said, case),
        How::Tolerated => match &old.json {
            Json::Number(text) => {
                let key = if text.contains(['.', 'e', 'E']) {
                    "fraction"
                } else {
                    "count"
                };
                let number = (key.to_owned(), New::stood(old));
                with.put(new, New::object(vec![number], Origin::of(old)));
            }
            Json::Null | Json::Bool(_) | Json::Text(_) | Json::List(_) | Json::Object(_) => {
                with.leave(new, old, LeftWhat::Value, said);
            }
        },
        How::Cap => cap(new, old, with, said),
        How::Dropped => said.changed(old, ChangeWord::Dropped),
        How::Choice | How::Arguments | How::Model => {}
    }
}

/// Returns the case of a switch that `old` becomes.
fn case(old: &Old, said: &mut Said) -> New {
    object(old, said, |fields, made, said| {
        match fields.required("port") {
            Some(port) if port.json != Json::Null => {
                made.put("port", value(port, Takes::Other, said));
            }
            port => made.stand_required("port", port, said),
        }
        if let Some(condition) = fields.required("condition") {
            made.put("when", guard(condition, said));
        }
    })
}

/// Adds to `with` the cases of the switch that an `if_else` whose guard is `condition` becomes, one case whose port is `true`, and its default port, `false`, where an edge leaves that port of the node `id`.
fn choice(
    condition: Option<&Old>,
    (id, around): (Option<&str>, &Around<'_>),
    with: &mut Made,
    said: &mut Said,
) {
    let mut case = Made::default();
    case.put("port", New::text("true", Origin::NOTHING));
    if let Some(condition) = condition {
        case.put("when", guard(condition, said));
    }
    let cases = vec![case.object(Origin::NOTHING)];
    with.put("cases", New::list(cases, Origin::NOTHING));
    if around.leaves(id, "false") {
        with.put("default_port", New::text("false", Origin::NOTHING));
    }
}

/// Returns the whole input that a call gives its callee, whose `data` is what `old`, the old node's arguments, becomes, or an empty object where it states none, and whose `scope` is the calling run's own.
fn arguments(old: Option<&Old>, said: &mut Said) -> New {
    let none = || New::object(Vec::new(), Origin::NOTHING);
    let data = old.map_or_else(none, |old| value(old, Takes::Expression, said));
    let mut input = Made::default();
    input.put("scope", New::expression("$.input.scope", Origin::NOTHING));
    input.put("data", data);
    input.object(old.map_or(Origin::NOTHING, Origin::of))
}

/// Adds to `with`, as `new`, the cap that `old`, a node's `cardinality`, becomes: 1 where its `mode` is `once` or is left out, which the old format took as `once`; and where it is `repeatable`, its `max_firings`, or none where it states none. A value of any other form is left as it stood, one with a most beside `once` among them.
fn cap(new: &str, old: &Old, with: &mut Made, said: &mut Said) {
    let mut inside = Fields::of(old);
    let (mode, most) = inside.as_mut().map_or((None, None), |inside| {
        let mode = inside.take("mode").map_or(Some("once"), Old::text);
        (mode, inside.take("max_firings"))
    });
    let others = inside.is_some_and(|inside| inside.rest().next().is_some());
    match (mode.filter(|_| !others), most) {
        (Some("once"), None) => with.put(new, New::bare("1".to_owned(), Origin::of(old))),
        (Some("repeatable"), None) => {}
        (Some("repeatable"), Some(most)) if is_count(most) => with.stand(new, Some(most)),
        (Some(_) | None, _) => with.leave(new, old, LeftWhat::Value, said),
    }
}

/// Returns whether `old` is a whole number of 1 or more.
fn is_count(old: &Old) -> bool {
    match &old.json {
        Json::Number(text) => {
            (text.parse::<f64>()).is_ok_and(|number| number >= 1.0 && number.fract() == 0.0)
        }
        Json::Null | Json::Bool(_) | Json::Text(_) | Json::List(_) | Json::Object(_) => false,
    }
}
