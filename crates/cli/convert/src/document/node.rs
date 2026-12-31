// SPDX-License-Identifier: Apache-2.0
//! A node of the old format (converting §3): the fields that every node has, under this format's names, then its own, which stood beside them, under `with`.
//!
//! A node to whose type the page gives no kind keeps its type as its `kind`, and its own fields as they stood; the fields that every node has are converted in it as in any other. A collect and a receive take no join and no guard here, and a receive no `on_error`, so each that one states is left.

use graphs::{Join, KindAndVersion};
use output::LeftWhat;

use super::own::own;
use super::trigger::trigger;
use super::{Around, Joins, object};
use crate::fields::{Fields, Made};
use crate::guard::guard;
use crate::kinds::{Becomes, becomes};
use crate::new::{New, Origin};
use crate::old::Old;
use crate::said::Said;
use crate::value::{Takes, value};

/// The fields of the old `retry`, each with its name here.
const RETRY: [(&str, &str); 4] = [
    ("maximum_attempts", "attempts"),
    ("initial_interval_seconds", "first_seconds"),
    ("backoff_coefficient", "factor"),
    ("non_retryable_error_types", "non_retryable_error_types"),
];

/// What an old node's type gave it.
pub(super) enum Kind<'o> {
    /// A kind, with its version.
    Is(String),
    /// None: the page gives none to the type that stands here.
    Left(&'o Old),
}

/// The fields that every node has, as an old node states them.
struct Common<'o> {
    /// `label`.
    label: Option<&'o Old>,
    /// `description`, of the node, or of its trigger where that gives it one.
    description: Option<&'o Old>,
    /// `join_rule`.
    join_rule: Option<&'o Old>,
    /// `when`.
    when: Option<&'o Old>,
    /// `on_error`.
    on_error: Option<&'o Old>,
    /// `retry`.
    retry: Option<&'o Old>,
    /// `timeout_seconds`, but an approval's, which is a field of its kind.
    timeout_seconds: Option<&'o Old>,
}

/// Returns the node that `old` becomes, with `around` it, and says what goes with it.
pub(super) fn node(old: &Old, around: &Around<'_>, said: &mut Said) -> New {
    let Some(mut fields) = Fields::of(old) else {
        said.left(old, LeftWhat::Value);
        return New::stood(old);
    };
    let (id, stated) = (fields.required("node_id"), fields.required("type"));
    let becomes =
        (stated.and_then(Old::text)).map_or(Becomes::Left, |stated| becomes(stated, around.kinds));
    let mut common = Common::taken(&mut fields, &becomes);
    let name = id.and_then(Old::text);
    let mut with = Made::default();
    let kind = match becomes {
        Becomes::Trigger => {
            let place = stated.unwrap_or(old);
            let described = &mut common.description;
            trigger((fields, place), described, (name, around), &mut with, said)
        }
        Becomes::Row(row) => {
            own((old, &row), &mut fields, (name, around), &mut with, said);
            with.leave_rest(fields, said);
            Kind::Is(row.kind.to_owned())
        }
        Becomes::Named(kind) => {
            for (field, old) in fields.rest() {
                with.put(field, value(old, Takes::Other, said));
            }
            Kind::Is(kind)
        }
        Becomes::Left => {
            for (field, old) in fields.rest() {
                with.stand(field, Some(old));
            }
            Kind::Left(stated.unwrap_or(old))
        }
    };
    let mut made = Made::default();
    made.stand_required("id", id, said);
    let kind = match kind {
        Kind::Is(kind) => {
            let from = stated.map_or(Origin::NOTHING, Origin::of);
            made.put("kind", New::text(&kind, from));
            KindAndVersion::written(&kind).map(|kind| kind.kind().0)
        }
        Kind::Left(place) => {
            made.stand("kind", stated);
            said.left(place, LeftWhat::Kind);
            None
        }
    };
    common.put(kind.as_deref(), around.joins(name), &mut made, said);
    if !with.is_empty() {
        made.put("with", with.object(Origin::NOTHING));
    }
    made.object(Origin::of(old))
}

impl<'o> Common<'o> {
    /// Takes the fields that every node has from `fields`, those of a node that `becomes` says the kind of.
    fn taken(fields: &mut Fields<'o>, becomes: &Becomes) -> Self {
        let window = matches!(becomes, Becomes::Row(row) if row.kind == "approval@1");
        Self {
            label: fields.take("label"),
            description: fields.take("description"),
            join_rule: fields.take("join_rule"),
            when: fields.take("when"),
            on_error: fields.take("on_error"),
            retry: fields.take("retry"),
            timeout_seconds: if window {
                None
            } else {
                fields.take("timeout_seconds")
            },
        }
    }

    /// Adds the fields to `made`, a node of the kind named `kind`, where it has one, which more than one edge enters where `joins` says so, under this format's names and in the order of document §2's table.
    fn put(self, kind: Option<&str>, joins: Joins, made: &mut Made, said: &mut Said) {
        let (collect, receive) = (kind == Some("collect"), kind == Some("receive"));
        made.stand("label", self.label);
        made.stand("description", self.description);
        match (self.join_rule, joins) {
            (Some(rule), _) if collect || receive => {
                made.leave("join_rule", rule, LeftWhat::Field, said);
            }
            (Some(rule), _) => {
                if rule.text().and_then(Join::written).is_some() {
                    made.stand("join", Some(rule));
                } else {
                    made.leave("join", rule, LeftWhat::Value, said);
                }
            }
            (None, Joins::Several) if !(collect || receive) => {
                let join = Join::LEFT_OUT.word();
                made.put("join", New::text(join, Origin::NOTHING));
            }
            (None, Joins::Several | Joins::OneOrNone) => {}
        }
        match self.when {
            Some(when) if collect || receive => made.leave("when", when, LeftWhat::Field, said),
            Some(when) => made.put("when", guard(when, said)),
            None => {}
        }
        match self.on_error {
            Some(stated) if receive => made.leave("on_error", stated, LeftWhat::Field, said),
            Some(stated) => match stated.text() {
                Some("fail_graph") => {
                    made.put("on_error", New::text("fail_run", Origin::of(stated)));
                }
                Some("continue") => made.stand("on_error", Some(stated)),
                Some(_) | None => made.leave("on_error", stated, LeftWhat::Value, said),
            },
            None => {}
        }
        if let Some(retry) = self.retry {
            let retry = object(retry, said, |fields, made, said| {
                for (old, new) in RETRY {
                    made.stand(new, fields.take(old));
                }
                made.leave_named("maximum_interval_seconds", fields, said);
            });
            made.put("retry", retry);
        }
        made.stand("timeout_seconds", self.timeout_seconds);
    }
}
