// SPDX-License-Identifier: Apache-2.0
//! An entry of a mounted process's stand-in, held to the port that it names and to what that port takes (scenario §2, §6 item 4).

use check::{Mounted, Node, Port};
use graphs::{EngineErrorType, FailsAnAttempt};
use machine::{entered, error_violated};
use pointer::Pointer;
use rehearsals::{Emission, Unfit};
use serde_json::{Map, Value};

/// Returns what `emission` emits: its `payload`, or an empty object where it leaves it out (scenario §2).
pub(crate) fn payload_of(emission: &Emission) -> Value {
    (emission.payload.clone()).unwrap_or_else(|| Value::Object(Map::new()))
}

/// Returns what item 4 finds of `emission`, the entry at `at` of the stand-in of `node`, whose work is `mounted`'s, in the order of the entry's fields: a `port` that the node does not have; and a `payload` that does not pass what the port takes, with its violation counted from the payload.
///
/// On a port that the kind's manifest states, the payload is held to a value's bound and to the port's schema, as the run holds an emission; on `failed`, which the node's shape gives it, it is an error, held by the machine's judge ([`error_violated`]): of a type that the kind states, or of one of the engine's that an attempt at the node's work can fail with ([`fails_mounted_work`]); and on a port that the node does not have, which states no schema, it is held to the bound alone (bounds §1).
pub(super) fn refused(
    node: &Node,
    mounted: &Mounted,
    emission: &Emission,
    at: &Pointer,
) -> Vec<Unfit> {
    let payload = payload_of(emission);
    let known = node.ports().contains(&emission.port);
    let violation = match mounted.ports().get(&emission.port) {
        None if known => error_violated(mounted.manifested(), &payload, fails_mounted_work),
        stated => entered(stated.map(Port::validator), &payload),
    };
    let unknown = (!known).then(|| Unfit::UnknownPort { at: at.key("port") });
    let refused = violation.map(|violation| Unfit::PayloadRefused {
        at: at.key("payload"),
        violation,
    });
    unknown.into_iter().chain(refused).collect()
}

/// Returns whether an attempt at the work of a mounted process can fail with `engine_type`, by the rule that holds an effect's `error` (errors §3.1, §5): with a type that an attempt of every kind can fail with; and with `attempt.no_runner` and `closing.missing`, the two that are made for a mounted process alone, which the published language counts of no kind, since a node of one takes no `retry`, and whose rows, unlike the others' of no kind, say of another attempt that none is made.
fn fails_mounted_work(engine_type: EngineErrorType) -> bool {
    match engine_type.error_type().fails_an_attempt() {
        FailsAnAttempt::OfEveryKind => true,
        FailsAnAttempt::OfNoKind => engine_type.another_attempt().is_some(),
        // The check refuses a kind that states `connection` in this build, so no checked kind takes one.
        FailsAnAttempt::OfAKindThatTakesAConnection | FailsAnAttempt::OfAKindThatStatesIt => false,
    }
}
