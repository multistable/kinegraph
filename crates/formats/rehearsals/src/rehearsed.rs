// SPDX-License-Identifier: Apache-2.0
//! What a rehearsal gives (scenario §6): how it stopped, what each arrival's call would have been answered, the run's record as it then stands, and each difference between what happened and what the scenario expected.
//!
//! Of what an arrival is answered, a message's reply is written; each other comes with the first arrival of its kind that a rehearsal gives the machine. Of the expectations, a difference of `status` and of an entry of `tokens` is written; one of an entry of `receipts` comes with the first message edge. The types are written, never read here.

use graphs::Name;
use own_members::own_members_only;
use pointer::Pointer;
use runs::record::Record;
use runs::{MessageReply, StartRefusal, Status};
use schemars::{JsonSchema, Schema};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

use crate::{ExpectedToken, ScenarioName};

/// What a rehearsal gives (scenario §6): the scenario's name, how the rehearsal stopped, written under the member `stopped`, with what that way holds, and the differences that it found.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(tag = "stopped", rename_all = "snake_case")]
#[schemars(transform = own_members_only)]
pub enum Rehearsed {
    /// The run ended. The expectations were read against its record.
    Ended {
        /// The scenario's name.
        scenario: ScenarioName,
        /// What the call of each arrival that was made would have been answered, in the order of the scenario's list.
        arrivals: Vec<ArrivalReply>,
        /// The run's record as it stands when the rehearsal stops (record §2), with the held clock's instants. No job of it is handed out, since a rehearsal has no worker (scenario §2): an attempt names none and has no `handed_out_at`, and where an attempt at an effect's work has ended, its `ended_at` is its `ready_at`. It is not kept as a run's record is (record §5), so it has no `expires_at`.
        record: Record,
        /// Each way in which what happened is not what was expected, in the order of the expectations. A scenario passes where there is none.
        differences: Vec<Difference>,
    },
    /// The run is live, and nothing more is due: its record says what it waits for (record §2.6). The expectations were read against its record.
    Waiting {
        /// The scenario's name.
        scenario: ScenarioName,
        /// What the call of each arrival that was made would have been answered, in the order of the scenario's list.
        arrivals: Vec<ArrivalReply>,
        /// The run's record as it stands when the rehearsal stops (record §2), with the held clock's instants. No job of it is handed out, since a rehearsal has no worker (scenario §2): an attempt names none and has no `handed_out_at`, and where an attempt at an effect's work has ended, its `ended_at` is its `ready_at`. It is not kept as a run's record is (record §5), so it has no `expires_at`.
        record: Record,
        /// Each way in which what happened is not what was expected, in the order of the expectations. A scenario passes where there is none.
        differences: Vec<Difference>,
    },
    /// The machine asked for the work of a node that has neither a stand-in nor an example. The rehearsal compared nothing.
    Unanswered {
        /// The scenario's name.
        scenario: ScenarioName,
        /// The node whose work was asked for.
        node: Name,
        /// What the call of each arrival that was made would have been answered, in the order of the scenario's list.
        arrivals: Vec<ArrivalReply>,
        /// The run's record as it stands when the rehearsal stops (record §2), with the held clock's instants. No job of it is handed out, since a rehearsal has no worker (scenario §2): an attempt names none and has no `handed_out_at`, and where an attempt at an effect's work has ended, its `ended_at` is its `ready_at`. It is not kept as a run's record is (record §5), so it has no `expires_at`.
        record: Record,
        /// None, since the rehearsal compared nothing.
        differences: [Difference; 0],
    },
    /// The start was refused (starts §2), so there is no run and no record. The rehearsal compared nothing.
    Refused {
        /// The scenario's name.
        scenario: ScenarioName,
        /// The step at which the start was refused, and its violation, as a start's refusal says both (starts §2).
        refusal: StartRefusal,
        /// None, since no arrival was made.
        arrivals: [ArrivalReply; 0],
        /// None, since the rehearsal compared nothing.
        differences: [Difference; 0],
    },
}

/// What the call of an arrival would have been answered (scenario §6, API §7.1): of a message, the reply of the call `message`, its verdict with the violation beside `violated`. An entry with no `verdict` is of an arrival of another kind, which a later build gives its machine: the reply of the call `stop` or `answer`, or the reason of a refusal.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(untagged)]
#[schemars(transform = with_a_reply_of_a_later_build)]
pub enum ArrivalReply {
    /// Of a message.
    Message(MessageReply),
}

/// Adds to the schema of [`ArrivalReply`] the case of what an arrival of another kind is answered: an object with no `verdict`, the member that each reply of a message holds, so that a message's reply that is not in form is refused.
fn with_a_reply_of_a_later_build(schema: &mut Schema) {
    let Some(Value::Array(cases)) = schema.get_mut("anyOf") else {
        return;
    };
    cases.push(json!({
        "type": "object",
        "title": "ArrivalReplyLater",
        "description": "Of a case that a later build adds: what the call of an arrival that is no message would have been answered, its reply's fields or the reason of its refusal (scenario §6).",
        "not": {"required": ["verdict"]},
    }));
}

/// A way in which what happened is not what was expected (scenario §6), by the expectation that it is of: each holds `at`, a JSON Pointer (RFC 6901) to the expectation in the scenario, `expected`, what the scenario holds there, and `found`, of that expectation's own kind, where something was found. Its cases are told apart by `at`: `/expect/status`, or an entry under `/expect/tokens`. A difference whose `at` is neither is of an expectation that a later build adds, such as an entry of `receipts`, with any `expected` and any `found`.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(untagged)]
#[schemars(deny_unknown_fields, transform = told_apart_by_at)]
pub enum Difference {
    /// Of `status`: the run stopped with another status.
    Status {
        /// `/expect/status`.
        at: Pointer,
        /// The status that the scenario expects.
        expected: Status,
        /// The run's status.
        found: Status,
    },
    /// Of an entry of `tokens`: no token after the point from which the entry was tried fits it.
    Token {
        /// The entry, under `/expect/tokens`.
        at: Pointer,
        /// The entry, as the scenario holds it.
        expected: ExpectedToken,
        /// The first token of the entry's node, on the entry's port where it names one, after the point from which the entry was tried. It is left out where there was none.
        #[serde(skip_serializing_if = "Option::is_none")]
        found: Option<FoundToken>,
    },
}

impl Difference {
    /// Returns the difference of `status` of a run that stopped with `found` where the scenario expects `expected`, at `/expect/status`, the pointer from whose text the published schema states the case's `at`.
    #[must_use]
    pub fn status(expected: Status, found: Status) -> Self {
        Self::Status {
            at: status_at(),
            expected,
            found,
        }
    }

    /// Returns the difference of the entry of `tokens` at `index`, from 0, which is `expected`, with `found`, the token found in its stead where there was one; its `at` is the entry under `/expect/tokens`, in the form that the published schema states of the case, as `a_difference_makes_its_own_at_in_the_form_that_the_published_schema_states` holds.
    #[must_use]
    pub fn token(index: usize, expected: ExpectedToken, found: Option<FoundToken>) -> Self {
        Self::Token {
            at: Pointer::root().key("expect").key("tokens").index(index),
            expected,
            found,
        }
    }
}

/// Returns the `at` of a difference of `status`, `/expect/status`.
fn status_at() -> Pointer {
    Pointer::root().key("expect").key("status")
}

/// The form of the `at` of a difference of an entry of `tokens`: the entry's index under `/expect/tokens` (RFC 6901).
const TOKEN_AT: &str = "^/expect/tokens/(0|[1-9][0-9]*)$";

/// States the `at` of each case of a difference in its own form, which tells the cases apart, and adds the case of an expectation that a later build adds: an `at` that is a JSON Pointer, as every case's is, of neither form, with any `expected` and any `found`, so that a difference of this build's expectation that is not in form is still refused.
fn told_apart_by_at(schema: &mut Schema) {
    let forms = [
        json!({"type": "string", "const": status_at().as_str()}),
        json!({"type": "string", "pattern": TOKEN_AT}),
    ];
    let Some(Value::Array(cases)) = schema.get_mut("anyOf") else {
        return;
    };
    let mut pointer = cases
        .first()
        .and_then(|case| case.pointer("/properties/at"))
        .cloned()
        .unwrap_or_else(|| json!({"type": "string"}));
    if let Value::Object(pointer) = &mut pointer {
        pointer.remove("description");
        pointer.insert("not".to_owned(), json!({"anyOf": forms}));
    }
    for (case, form) in cases.iter_mut().zip(&forms) {
        if let Some(Value::Object(at)) = case.pointer_mut("/properties/at") {
            let said = at.remove("description");
            at.clear();
            at.extend(form.as_object().cloned().unwrap_or_default());
            if let Some(said) = said {
                at.insert("description".to_owned(), said);
            }
        }
    }
    cases.push(json!({
        "type": "object",
        "title": "DifferenceLater",
        "description": "Of a case that a later build adds: a difference of an expectation that this build does not state, such as an entry of `receipts`, whose `at` is a JSON Pointer that is neither `/expect/status` nor an entry under `/expect/tokens`.",
        "properties": {
            "at": pointer,
            "expected": {},
            "found": {},
        },
        "required": ["at", "expected"],
    }));
}

/// A token found in the stead of an entry of `tokens` (scenario §6): its port, and what its payload holds at each of the entry's pointers.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct FoundToken {
    /// The token's port.
    pub port: Name,
    /// What its payload holds at each of the entry's pointers. A pointer that leads nowhere in the payload is left out.
    pub holds: BTreeMap<Pointer, Value>,
}
