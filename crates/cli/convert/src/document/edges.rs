// SPDX-License-Identifier: Apache-2.0
//! An edge and a message edge of the old format (converting §3): the ends, the port, the guard and what a message edge sends, under the names that this format has for them.

use crate::fields::{Fields, Made};
use crate::guard::guard;
use crate::new::{New, Origin};
use crate::old::Old;
use crate::said::Said;
use crate::value::{Takes, value};

use super::object;

/// Returns the edge that `old` becomes: its `id` goes, since an edge has no name here.
pub(super) fn edge(old: &Old, said: &mut Said) -> New {
    object(old, said, |fields, made, said| {
        fields.dropped("id", said);
        ends(fields, made, said);
        when(fields, made, said);
    })
}

/// Returns the message edge that `old` becomes: where it states no payload, the new one states an empty object, which the old one then sent.
pub(super) fn message(old: &Old, said: &mut Said) -> New {
    object(old, said, |fields, made, said| {
        made.stand_required("id", fields.required("id"), said);
        ends(fields, made, said);
        made.stand_required("receive", fields.required("receive"), said);
        let payload = fields.take("payload");
        made.put(
            "payload",
            payload.map_or_else(
                || New::object(Vec::new(), Origin::NOTHING),
                |payload| value(payload, Takes::Expression, said),
            ),
        );
        when(fields, made, said);
    })
}

/// Adds the two ends and the port of `fields`, an edge's or a message edge's, to `made`.
fn ends(fields: &mut Fields<'_>, made: &mut Made, said: &mut Said) {
    made.stand_required("from", fields.required("source"), said);
    made.stand("port", fields.take("source_port"));
    made.stand_required("to", fields.required("target"), said);
}

/// Adds the guard of `fields`, an edge's or a message edge's, to `made`.
fn when(fields: &mut Fields<'_>, made: &mut Made, said: &mut Said) {
    if let Some(condition) = fields.take("condition") {
        made.put("when", guard(condition, said));
    }
}
