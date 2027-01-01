// SPDX-License-Identifier: Apache-2.0
//! What the work of a mounted process emits in a rehearsal (scenario §2, §4): an emission for each entry of the node's stand-in, or the first example of its kind's manifest as its one emission.

use canonical::{list, whole};
use graphs::Example;
use machine::firing_key;
use rehearsals::{Emission, StandIn};
use runs::{ArrivalId, Attempt, Emitted, Firing, Instant, Occurrence, duration_of};

use super::answer::Owed;
use crate::Fault;
use crate::reader::payload_of;

/// Returns the emissions that are owed for `attempt` at the work of a mounted process, in the order of the entries of `stand_in`, its node's, each due its `after_seconds` after the command's instant; or, with no stand-in, the one that `example` gives, the first of its kind's manifest, as the firing starts; or none with neither (scenario §2, §4).
///
/// A stand-in with no entry owes nothing, and leaves its firing open. Entries after the one that closes the firing are owed as the others are, and the machine refuses each.
///
/// # Errors
///
/// [`Fault::NoAnswer`], where the stand-in is an effect's, which the reader refuses (scenario §6, item 4), so no input is known to reach it.
pub(super) fn owed(
    stand_in: Option<&StandIn>,
    example: Option<&Example>,
    attempt: &Attempt,
) -> Result<Option<Owed>, Fault> {
    let entries = match stand_in {
        Some(StandIn::Emits { emits }) => emits.clone(),
        Some(StandIn::Answer(_) | StandIn::Attempts { attempts: _ }) => {
            return Err(Fault::NoAnswer {
                node: attempt.node.clone(),
            });
        }
        None => match example {
            Some(Example {
                with: _,
                port,
                output,
            }) => vec![Emission {
                port: port.clone(),
                payload: Some(output.clone()),
                after_seconds: None,
            }],
            None => return Ok(None),
        },
    };
    let owed = (1..).zip(&entries);
    let owed = owed.map(|(number, entry)| (due(entry, attempt), emitted(entry, number, attempt)));
    Ok(Some(owed.collect()))
}

/// Returns the instant at which `entry` is due, its `after_seconds` after the instant of the command that asked for `attempt`, which is the one from which the attempt may start, since the work of a mounted process is tried once and waits for nothing (machine §5.2). Seconds below 0, which the scenario's schema refuses, would add nothing.
fn due(entry: &Emission, attempt: &Attempt) -> Instant {
    let after = duration_of(entry.after_seconds.unwrap_or_default()).unwrap_or_default();
    attempt.not_before.later_by(after)
}

/// Returns the occurrence of `entry`, the entry numbered `number`, from 1, of what `attempt` emits. Its id, as its emitter gives it, is the canonical form of the list of its firing's key and the entry's number (scenario §4).
fn emitted(entry: &Emission, number: u32, attempt: &Attempt) -> Occurrence {
    let firing = firing_key(&attempt.node, &attempt.tag);
    Occurrence::Emitted(Emitted {
        id: ArrivalId(list([firing.as_str(), whole(number).as_str()])),
        firing: Firing {
            node: attempt.node.clone(),
            tag: attempt.tag.clone(),
        },
        port: entry.port.clone(),
        payload: payload_of(entry),
    })
}
