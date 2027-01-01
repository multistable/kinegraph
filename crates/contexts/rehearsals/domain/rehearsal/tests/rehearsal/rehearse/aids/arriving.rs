// SPDX-License-Identifier: Apache-2.0
//! The scenarios of the suite that hold arrivals, each of the document [`Document::Nudged`], whose receive `nudge` takes a text `by`; and those of a mounted process whose stand-in closes nothing beside a wait, or that follows the receive.

use serde_json::{Value, json};

use super::super::documents::{Document, Packed};
use super::{Example, Rehearsal, rehearsal};

/// Returns the arrival of a message for the receive `nudge`, which holds `by` and says no `after_seconds`.
#[cfg(test)]
fn untimed(by: &str) -> Value {
    json!({"message": {"receive": "nudge", "payload": {"by": by}}})
}

/// Returns the arrival of a message for the receive `nudge`, `after_seconds` after the run's start, which holds `by`.
#[cfg(test)]
fn nudge(after_seconds: impl Into<Value>, by: &str) -> Value {
    let mut arrival = untimed(by);
    arrival["after_seconds"] = after_seconds.into();
    arrival
}

/// Returns `arrival` with the message's id `id`.
#[cfg(test)]
fn named(mut arrival: Value, id: &str) -> Value {
    arrival["message"]["id"] = json!(id);
    arrival
}

/// Returns the scenario `name` of the document whose receive takes `cap` messages and that holds the mounted process as `packed` says, with the fields of `more`.
#[cfg(test)]
fn nudged(name: &'static str, cap: u32, packed: Packed, more: Value) -> Rehearsal {
    rehearsal(name, Document::Nudged(cap, packed), Example::None, more)
}

/// Returns the scenarios of what each arrival is answered, and of two that are due at one instant; and that of an arrival of each kind.
#[cfg(test)]
pub(super) fn answered() -> Vec<Rehearsal> {
    let held = json!({"by": 5});
    let told = |first: &str, second: &str| {
        json!({"tokens": [
            {"node": "told", "holds": {"/value": first}},
            {"node": "told", "holds": {"/value": second}}
        ]})
    };
    vec![
        nudged("no arrival", 2, Packed::No, json!({})),
        nudged(
            "an arrival of each verdict of a cap of two",
            2,
            Packed::No,
            json!({"arrivals": [
                nudge(90, "Zoe"),
                nudge(10, "Ann"),
                {"after_seconds": 5, "message": {"receive": "hurry", "payload": {"by": "Ann"}}},
                {"after_seconds": 20, "message": {"receive": "nudge", "payload": held}},
                named(nudge(25, "Ann"), "2"),
                named(nudge(30, "Bob"), "second"),
                nudge(40, "Cy")
            ]}),
        ),
        nudged(
            "two messages for a receive of one",
            1,
            Packed::No,
            json!({"arrivals": [nudge(0, "Ann"), nudge(0, "Bob")]}),
        ),
        nudged(
            "two messages at one instant",
            2,
            Packed::No,
            json!({"arrivals": [nudge(5, "Bob"), nudge(5, "Ann")], "expect": told("Bob", "Ann")}),
        ),
        nudged(
            "two messages at one instant, expected the other way round",
            2,
            Packed::No,
            json!({"arrivals": [nudge(5, "Bob"), nudge(5, "Ann")], "expect": told("Ann", "Bob")}),
        ),
        nudged(
            "an arrival of each kind",
            2,
            Packed::No,
            json!({"arrivals": [
                {"answer": {"node": "pause", "answer": "approve"}},
                nudge(5, "Ann"),
                {"message": {"node": "pause", "name": "note", "payload": {"by": "Ann"}}},
                {"answer": {"node": "pause", "answer": "again"}},
                {"after_seconds": 5, "stop": {}}
            ]}),
        ),
    ]
}

/// Returns the scenarios of arrivals beside a mounted process: of which goes first at one instant, of how a rehearsal stops, two of them in a run that starts at an instant of its own, and of the process that fires once for each message.
#[cfg(test)]
pub(super) fn beside_work() -> Vec<Rehearsal> {
    let late = json!([nudge(200, "Cy"), nudge(10.5, "Ann"), nudge(90, "Bob")]);
    let packs = json!({"pack": {"emits": [
        {"port": "packed", "payload": {"boxes": 2}},
        {"port": "lost", "after_seconds": 120}
    ]}});
    let open = json!({"pack": {"emits": []}});
    let at = "2026-12-21T09:30:00+00:00";
    vec![
        nudged(
            "arrivals at the instants at which a step's work is due",
            2,
            Packed::BesideTheWait,
            json!({"arrivals": [nudge(60, "Bob"), untimed("Ann")], "stand_ins": packs}),
        ),
        nudged(
            "one arrival, and none after the end",
            3,
            Packed::BesideTheWait,
            json!({"at": at, "arrivals": [named(nudge(10.5, "Ann"), "2")], "stand_ins": packs}),
        ),
        nudged(
            "one arrival, and two after the end",
            3,
            Packed::BesideTheWait,
            json!({"at": at, "arrivals": late, "stand_ins": packs}),
        ),
        nudged(
            "nothing closed beside a wait",
            2,
            Packed::BesideTheWait,
            json!({"stand_ins": open}),
        ),
        nudged(
            "nothing closed beside a wait and an arrival after it",
            2,
            Packed::BesideTheWait,
            json!({"arrivals": [nudge(120, "Ann")], "stand_ins": open}),
        ),
        nudged(
            "nothing that packs between two arrivals",
            2,
            Packed::AfterTheWait,
            json!({"arrivals": [nudge(120, "Bob"), nudge(10, "Ann")]}),
        ),
        nudged(
            "two messages, each packed",
            2,
            Packed::AfterTheReceive,
            json!({
                "arrivals": [nudge(10, "Ann"), nudge(20, "Bob")],
                "stand_ins": {"pack": {"emits": [
                    {"port": "packed", "payload": {"boxes": 2}, "after_seconds": 15}
                ]}}
            }),
        ),
    ]
}
