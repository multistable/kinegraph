// SPDX-License-Identifier: Apache-2.0
//! What arrives for a generated run after its start: occurrences of any key or node; the timers of its waits; the settlements of the attempts at the work of its effects and its mounted processes; and the emissions of its mounted processes.

use std::time::Duration;

use json_strategies::values;
use proptest::prelude::{Just, Strategy, any, prop_oneof};
use runs::{
    AttemptKey, Failure, Found, Made, Occurrence, Pointer, Settled, Settlement, TimerKey, Violation,
};
use serde_json::{Value, json};

use super::{MOST_ATTEMPTS, Timed};
use crate::settlements::{self, Again};
use crate::{attempt_settled_as, emitted, started, wait_timer};

/// An occurrence that may arrive after a start: one of any key, or one that names a node whose firing waits for an occurrence, by its place among them, counted around.
#[derive(Clone, Debug)]
pub(super) enum Later {
    /// Another start of the run, a timer that fired, an attempt that settled or an emission, under a key or of a node of any text.
    Any(Box<Occurrence>),
    /// The `timer_fired` of the wait at this place.
    Fire(usize),
    /// The settlement, by its place among [`settlement`]'s, of the attempt of this number at the job of the effect or the mounted process at this place.
    Settle(usize, u32, usize),
    /// The emission, by its place among [`emission`]'s, of the mounted process at this place, with the first, the second or the third of three ids that every node's emissions share.
    Emit(usize, u32, usize),
}

/// Returns a settlement by its place: a result that passes, two that do not, and, each once saying that it may be tried again and once that it may not, a `shop.busy`, a `shop.bad` with no `details`, which does not pass, and a failure of a type that the kind does not state; a `shop.busy` and a `shop.lost` that each name a wait of 90 seconds; an `attempt.crashed`, a type that a library makes, which may be tried again; two failures that the engine made, an `attempt.lost`, which may be tried again, and a `failure.violated` that says it may not; and nothing, which the work of a mounted process alone settles with.
fn settlement(place: usize) -> Settled {
    let given = |error_type: &str, again| settlements::failure(error_type, &Value::Null, again);
    let failure =
        |error_type: &str, again| Settled::Given(Settlement::Failure(given(error_type, again)));
    let ninety = Again::After(Duration::from_secs(90));
    let by_the_engine = |failure: Failure| Settled::Made(Made::new(failure).unwrap());
    match place % 15 {
        0 => Settled::Given(Settlement::Result(json!({}))),
        1 => Settled::Given(Settlement::Result(json!(5))),
        2 => failure("shop.busy", Again::May),
        3 => failure("shop.busy", Again::MayNot),
        4 => failure("shop.bad", Again::May),
        5 => failure("shop.bad", Again::MayNot),
        6 => failure("shop.lost", Again::May),
        7 => failure("shop.lost", Again::MayNot),
        8 => failure("shop.busy", ninety),
        9 => failure("shop.lost", ninety),
        10 => Settled::Given(Settlement::Result(json!([]))),
        11 => failure("attempt.crashed", Again::May),
        12 => by_the_engine(given("attempt.lost", Again::May)),
        13 => {
            let mut violated = given("failure.violated", Again::MayNot);
            violated.error.details = Some(
                Violation {
                    at: Pointer::root().key("type"),
                    expected: "a stated error type".to_owned(),
                    found: Found::String,
                }
                .details(),
            );
            by_the_engine(violated)
        }
        _ => Settled::Nothing,
    }
}

/// Returns occurrences that may arrive after a start: another start of the run, a timer that fired, an attempt that settled and an emission, each under a key or of a node of any text, the timer of one of the document's waits, which may fire more than once, and, most often, a settlement of an attempt of an effect or a mounted process, of its first more often than of another, which may settle more than once, and an emission of a mounted process.
pub(super) fn later() -> impl Strategy<Value = Later> {
    let attempt = prop_oneof![3 => Just(1), 1 => 1..=MOST_ATTEMPTS];
    prop_oneof![
        1 => values().prop_map(|event| Later::Any(Box::new(started("t0", event)))),
        1 => "(?s).{0,6}"
            .prop_map(|key| Later::Any(Box::new(Occurrence::TimerFired { key: TimerKey(key) }))),
        1 => ("(?s).{0,6}", values()).prop_map(|(key, result)| Later::Any(Box::new(
            Occurrence::AttemptSettled {
                key: AttemptKey(key),
                settlement: Settled::Given(Settlement::Result(result))
            }
        ))),
        1 => ("(?s).{0,6}", values()).prop_map(|(node, payload)| Later::Any(Box::new(emitted(&node, "0", "done", payload)))),
        2 => any::<usize>().prop_map(Later::Fire),
        3 => (any::<usize>(), 0_u32..3, any::<usize>())
            .prop_map(|(place, id, emitted)| Later::Emit(place, id, emitted)),
        3 => (any::<usize>(), attempt, any::<usize>())
            .prop_map(|(place, number, settled)| Later::Settle(place, number, settled)),
    ]
}

/// Returns the emission of the mounted process `node` with the id `id`, by its place: on `done`, an object, which passes, and a number, which does not; on `left`, an object; on `failed`, a `shop.busy`, which passes, a `shop.bad` with no `details`, an `attempt.crashed`, which is no error of the kind, and a number, none of which does; and one on a port that the node does not have.
fn emission(node: &str, id: &str, place: usize) -> Occurrence {
    let error = |error_type: &str| json!({"type": error_type, "message": "m"});
    let (port, payload) = match place % 8 {
        0 => ("done", json!({})),
        1 => ("done", json!(5)),
        2 => ("left", json!({"why": "late"})),
        3 => ("failed", error("shop.busy")),
        4 => ("failed", error("shop.bad")),
        5 => ("failed", error("attempt.crashed")),
        6 => ("failed", json!(5)),
        _ => ("nowhere", json!({})),
    };
    emitted(node, id, port, payload)
}

impl Later {
    /// Returns the occurrence, of a run whose nodes that wait for one are `timed`; none where the node at its place is not one that it is of.
    pub(super) fn of(self, timed: &[Timed]) -> Option<Occurrence> {
        let at = |place: usize| timed.get(place % timed.len().max(1));
        match self {
            Self::Any(occurrence) => Some(*occurrence),
            Self::Fire(place) => match at(place)? {
                Timed::Wait(wait) => Some(Occurrence::TimerFired {
                    key: wait_timer(wait),
                }),
                Timed::Effect(_) | Timed::Mounted(_) => None,
            },
            Self::Settle(place, number, which) => match at(place)? {
                Timed::Effect(node) | Timed::Mounted(node) => {
                    Some(attempt_settled_as(node, number, settlement(which)))
                }
                Timed::Wait(_) => None,
            },
            Self::Emit(place, id, which) => match at(place)? {
                Timed::Mounted(node) => Some(emission(node, &id.to_string(), which)),
                Timed::Wait(_) | Timed::Effect(_) => None,
            },
        }
    }
}

/// Returns the occurrences that settle the firing of `timed` where it is at work, each drawn from `finals`: the timer of a wait; the settlement of each attempt of an effect, first to last, after the last of which its job is closed, whatever settled it; and of a mounted process an emission with an id of its own, which closes its firing unless it is on a port that the node does not have, and then the settlement of its one attempt, which closes it where the emission did not.
pub(super) fn at_last(timed: &Timed, finals: &mut impl Iterator<Item = usize>) -> Vec<Occurrence> {
    let mut next = || finals.next().unwrap_or(0);
    match timed {
        Timed::Wait(wait) => vec![Occurrence::TimerFired {
            key: wait_timer(wait),
        }],
        Timed::Effect(effect) => (1..=MOST_ATTEMPTS)
            .map(|number| attempt_settled_as(effect, number, settlement(next())))
            .collect(),
        Timed::Mounted(mounted) => vec![
            emission(mounted, mounted, next()),
            attempt_settled_as(mounted, 1, settlement(next())),
        ],
    }
}
