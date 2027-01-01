// SPDX-License-Identifier: Apache-2.0
//! What a scenario's arrivals give the machine (scenario §3, §4): of a message for a receive, the `message` that its call would record, due at the run's start and its `after_seconds`. Each other arrival is one that this build does not carry out, by its place in the scenario.

use canonical::whole;
use pointer::Pointer;
use rehearsals::{Arrival, Message};
use runs::{ArrivalId, Instant, MessageFor, Occurrence, Sender, duration_of};

use super::{REHEARSAL, Uncarried};

/// What an arrival comes to: the occurrence that it gives the machine, with the instant at which it is due; or, where this build does not carry it out, its place.
pub(super) type Arriving = Result<(Instant, Occurrence), Uncarried>;

/// Returns what each of `arrivals`, a scenario's, comes to in a run that starts at `started`, in the list's order.
pub(super) fn arriving(arrivals: &[Arrival], started: Instant) -> Vec<Arriving> {
    (1..)
        .zip(arrivals)
        .enumerate()
        .map(|(index, (number, arrival))| {
            given(arrival, number, started).ok_or_else(|| Uncarried::Arrival {
                at: Pointer::root().key("arrivals").index(index),
            })
        })
        .collect()
}

/// Returns the occurrence that `arrival`, the entry numbered `number`, from 1, gives the machine, with the instant at which it is due, `started` and its `after_seconds`; or none where this build does not carry it out: a message for a process, a person's answer, and a request to stop.
///
/// The message's id is the one that the scenario gives, or the entry's number as text, and `rehearsal` is who sent it (scenario §1, §3). Seconds below 0, which the scenario's schema refuses, would add nothing.
fn given(arrival: &Arrival, number: u32, started: Instant) -> Option<(Instant, Occurrence)> {
    match arrival {
        Arrival::Message {
            after_seconds,
            message:
                Message::ToReceive {
                    receive,
                    payload,
                    id,
                },
        } => {
            let after = duration_of(after_seconds.unwrap_or_default()).unwrap_or_default();
            let id = id.clone().unwrap_or_else(|| whole(number));
            let message = runs::Message {
                id: ArrivalId(id),
                r#for: MessageFor::Receive(receive.clone()),
                payload: payload.clone(),
                sender: Sender::Principal(REHEARSAL.to_owned()),
            };
            Some((started.later_by(after), Occurrence::Message(message)))
        }
        Arrival::Message {
            after_seconds: _,
            message:
                Message::ToProcess {
                    node: _,
                    tag: _,
                    name: _,
                    payload: _,
                    id: _,
                },
        }
        | Arrival::Answer {
            after_seconds: _,
            answer: _,
        }
        | Arrival::Stop {
            after_seconds: _,
            stop: _,
        } => None,
    }
}
