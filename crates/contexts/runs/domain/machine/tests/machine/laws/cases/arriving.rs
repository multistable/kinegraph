// SPDX-License-Identifier: Apache-2.0
//! What arrives for a generated run after its start: occurrences of any key or node; the timers of its waits; the settlements of the attempts at the work of its effects and its mounted processes; the emissions of its mounted processes; and the messages for its receives.

use std::time::Duration;

use json_strategies::values;
use proptest::prelude::{Just, Strategy, any, prop_oneof};
use runs::{
    AttemptKey, Failure, Found, Made, Occurrence, Pointer, Settled, Settlement, TimerKey, Violation,
};
use serde_json::{Value, json};

use super::{Due, MOST_ATTEMPTS, Timed, receiving};
use crate::messages::message;
use crate::settlements::{self, Again};
use crate::{attempt_settled_under, emitted, emitted_under, started, wait_timer_under};

/// An occurrence that may arrive after a start: one of any key, one that names a firing that may wait for such an occurrence, by its place among those that may, counted around, or a message.
#[derive(Clone, Debug)]
pub(super) enum Later {
    /// Another start of the run, a timer that fired, an attempt that settled or an emission, under a key or of a node of any text.
    Any(Box<Occurrence>),
    /// The `timer_fired` of the firing of a wait at this place.
    Fire(usize),
    /// The settlement, by its place among [`settlement`]'s, of the attempt of this number at the job of the firing of an effect or a mounted process at this place.
    Settle(usize, u32, usize),
    /// The emission, by its place among [`emission`]'s, of the firing of a mounted process at this place, with one of four ids that every firing's emissions and every message share.
    Emit(usize, u32, usize),
    /// The message for the receive that [`receive_at`] gives of this place, or for no receive of the document, with one of the four ids and this payload.
    Message(usize, u32, Value),
}

/// Returns a settlement by its place: a result that passes, two that do not, and, each once saying that it may be tried again and once that it may not, a `shop.busy`, a `shop.bad` with no `details`, which does not pass, and a failure of a type that the kind does not state; a `shop.busy` and a `shop.lost` that each name a wait of 90 seconds; an `attempt.crashed`, a type that a library makes, which may be tried again; two failures that the engine made, an `attempt.lost`, which may be tried again, and a `failure.violated` that says it may not; and nothing, which the work of a mounted process alone settles with. The `attempt.crashed` and nothing have two places each.
fn settlement(place: usize) -> Settled {
    let given = |error_type: &str, again| settlements::failure(error_type, &Value::Null, again);
    let failure =
        |error_type: &str, again| Settled::Given(Settlement::Failure(given(error_type, again)));
    let ninety = Again::After(Duration::from_secs(90));
    let by_the_engine = |failure: Failure| Settled::Made(Made::new(failure).unwrap());
    match place % 17 {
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
        11 | 15 => failure("attempt.crashed", Again::May),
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

/// Returns what may arrive after a start, one occurrence or two: another start of the run, a timer that fired, an attempt that settled and an emission, each under a key or of a node of any text, the timer of one of the document's waits, which may fire more than once, and, most often, a settlement of an attempt of an effect or a mounted process, of its first more often than of another, which may settle more than once, an emission of a mounted process, and a message, whose payload is an object or a value of any form; or such an emission and then a message of its id, whose payload every receive takes.
pub(super) fn later() -> impl Strategy<Value = Vec<Later>> {
    let attempt = prop_oneof![3 => Just(1), 1 => 1..=MOST_ATTEMPTS];
    let payload = prop_oneof![2 => Just(json!({"a": 1})), 1 => values()];
    let one = prop_oneof![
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
        3 => (any::<usize>(), 0_u32..4, any::<usize>())
            .prop_map(|(place, id, emitted)| Later::Emit(place, id, emitted)),
        3 => (any::<usize>(), attempt, any::<usize>())
            .prop_map(|(place, number, settled)| Later::Settle(place, number, settled)),
        10 => (any::<usize>(), 0_u32..4, payload)
            .prop_map(|(place, id, payload)| Later::Message(place, id, payload)),
    ];
    let of_one_id = (any::<[usize; 3]>(), 0_u32..4).prop_map(|([firing, emitted, receive], id)| {
        vec![
            Later::Emit(firing, id, emitted),
            Later::Message(receive, id, json!({"a": 1})),
        ]
    });
    prop_oneof![2 => one.prop_map(|one| vec![one]), 1 => of_one_id]
}

/// Returns the emission of the firing `due` of a mounted process with the id `id`, by its place: on `done`, an object, which passes, and a number, which does not; on `left`, an object; on `failed`, a `shop.busy`, which passes, a `shop.bad` with no `details`, an `attempt.crashed`, which is no error of the kind, and a number, none of which does; and one, at two places, on a port that the node does not have.
fn emission(due: &Due, id: &str, place: usize) -> Occurrence {
    let error = |error_type: &str| json!({"type": error_type, "message": "m"});
    let (port, payload) = match place % 9 {
        0 => ("done", json!({})),
        1 => ("done", json!(5)),
        2 => ("left", json!({"why": "late"})),
        3 => ("failed", error("shop.busy")),
        4 => ("failed", error("shop.bad")),
        5 => ("failed", error("attempt.crashed")),
        6 => ("failed", json!(5)),
        _ => ("nowhere", json!({})),
    };
    emitted_under(due.timed.node(), &due.tag, id, port, payload)
}

/// Returns the receive at `place` of `receives`, counted around three times and then one place more, which holds none.
fn receive_at(receives: &[String], place: usize) -> Option<&String> {
    let places = 3 * receives.len();
    let place = place % (places + 1);
    (place < places).then(|| &receives[place % receives.len()])
}

impl Later {
    /// Returns the node of the receive and the id of the message that this is, where it is one for one of `receives`.
    pub(super) fn message(&self, receives: &[String]) -> Option<(String, String)> {
        match self {
            Self::Message(place, id, _) => {
                let receive = receive_at(receives, *place)?;
                Some((receive.clone(), id.to_string()))
            }
            Self::Any(_) | Self::Fire(_) | Self::Settle(_, _, _) | Self::Emit(_, _, _) => None,
        }
    }

    /// Returns the occurrence, of a run whose firings that may wait for one are `due`, and whose receives are those of the nodes `receives`: of the firing at its place among those that may wait for its like, counted around; none where no firing may.
    pub(super) fn of(self, due: &[Due], receives: &[String]) -> Option<Occurrence> {
        let at = |place: usize, waits: fn(&Timed) -> bool| {
            let due: Vec<&Due> = due.iter().filter(|due| waits(&due.timed)).collect();
            due.get(place % due.len().max(1)).copied()
        };
        match self {
            Self::Any(occurrence) => Some(*occurrence),
            Self::Fire(place) => {
                let due = at(place, |timed| matches!(timed, Timed::Wait(_)))?;
                Some(Occurrence::TimerFired {
                    key: wait_timer_under(due.timed.node(), &due.tag),
                })
            }
            Self::Settle(place, number, which) => {
                let due = at(place, |timed| !matches!(timed, Timed::Wait(_)))?;
                let settled = settlement(which);
                Some(attempt_settled_under(
                    due.timed.node(),
                    &due.tag,
                    number,
                    settled,
                ))
            }
            Self::Emit(place, id, which) => {
                let due = at(place, |timed| matches!(timed, Timed::Mounted(_)))?;
                Some(emission(due, &id.to_string(), which))
            }
            Self::Message(place, id, payload) => {
                let receive = receive_at(receives, place)
                    .map_or_else(|| "nowhere".to_owned(), |node| receiving::named(node));
                Some(message(&id.to_string(), &receive, payload))
            }
        }
    }
}

/// Returns the occurrences that settle the firing `due` where it is at work, each drawn from `finals`: the timer of a wait; the settlement of each attempt of an effect, first to last, after the last of which its job is closed, whatever settled it; and of a mounted process an emission with an id of its own, which closes its firing unless it is on a port that the node does not have, and then the settlement of its one attempt, which closes it where the emission did not.
pub(super) fn at_last(due: &Due, finals: &mut impl Iterator<Item = usize>) -> Vec<Occurrence> {
    let mut next = || finals.next().unwrap_or(0);
    let tag = &due.tag;
    match &due.timed {
        Timed::Wait(wait) => vec![Occurrence::TimerFired {
            key: wait_timer_under(wait, tag),
        }],
        Timed::Effect(effect) => (1..=MOST_ATTEMPTS)
            .map(|number| attempt_settled_under(effect, tag, number, settlement(next())))
            .collect(),
        Timed::Mounted(mounted) => vec![
            emission(due, &format!("{mounted} {}", tag.0), next()),
            attempt_settled_under(mounted, tag, 1, settlement(next())),
        ],
    }
}
