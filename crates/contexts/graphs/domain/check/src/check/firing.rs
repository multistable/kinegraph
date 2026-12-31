// SPDX-License-Identifier: Apache-2.0
//! What a node says of its firing: its guard, its join and what its failure does (document §2). A
//! receive says none of the three, since it has no firing (foundations §2.5).

use graphs::{Join, OnError, Rule};
use pointer::Pointer;
use serde_json::{Map, Value};

use crate::findings::{Findings, Refused};
use crate::forms::{guard, optional};
use crate::graph::Guard;
use crate::kinds::{Carried, Core};

/// Returns the six joins, each by its word, in the order of foundations §2.2's table, as the
/// published language states them.
fn joins() -> [(&'static str, Join); 6] {
    Join::ALL.map(|join| (join.word(), join))
}

/// Returns what a node's failure does, each by its word, in the order of document §2's row, as
/// the published language states them (foundations §2.3).
fn on_errors() -> [(&'static str, OnError); 2] {
    OnError::ALL.map(|on_error| (on_error.word(), on_error))
}

/// What a node says of its firing, each as judged, and none where it does not say it.
pub(super) struct Firing {
    /// Its guard.
    pub(super) when: Result<Option<Guard>, Refused>,
    /// Its join.
    pub(super) join: Result<Option<Join>, Refused>,
    /// What its failure does.
    pub(super) on_error: Result<Option<OnError>, Refused>,
}

/// Judges what a node, `object` at `at`, says of its firing, by what its kind is to this build,
/// where it was read. A receive has no firing (foundations §2.5), so it says nothing of one, and
/// each of the three that it states is refused at its field, whatever it holds (document §7, 9).
pub(super) fn firing(
    findings: &mut Findings,
    at: &Pointer,
    object: &Map<String, Value>,
    carried: Option<Carried>,
) -> Firing {
    if carried != Some(Carried::Core(Core::Receive)) {
        return Firing {
            when: optional(findings, at, object, "when", guard),
            join: findings.one_of(at, object, "join", &joins()),
            on_error: findings.one_of(at, object, "on_error", &on_errors()),
        };
    }
    let stated = ["join", "when", "on_error"].into_iter();
    for field in stated.filter(|field| object.contains_key(*field)) {
        let quoted = Value::from(field);
        let message = format!("A receive takes no {quoted}, since it has no firing.");
        findings.add(at.key(field), Rule::FieldNotTaken, message);
    }
    Firing {
        when: Ok(None),
        join: Ok(None),
        on_error: Ok(None),
    }
}
