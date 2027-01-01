// SPDX-License-Identifier: Apache-2.0
//! A message that arrives for a run (machine §5.8, foundations §2.5): the verdict that it gets, and the firings that one which a receive admits starts, one of each node of the receive's region, under the tag that the message's token makes.

use std::num::NonZeroU32;

use check::{Graph, Node, Receive, Shape};
use graphs::Name;
use runs::state::TokenId;
use runs::{
    Command, Instant, JudgedMessage, Message, MessageFor, MessageReply, Reached, State, Status,
    Taken, Token,
};

use crate::keys::{arrival_token_id, tag_made};
use crate::ready::fire_under;
use crate::regions::Region;
use crate::values::violation::entered;

/// What a message comes to: what the step makes of the run's state, with the commands before the run's end, or none where it changes nothing; and what the machine made of the message, which whoever sent it is answered.
pub(crate) struct Judged {
    /// The state after the message, and the commands.
    pub(crate) taken: Option<(State, Vec<Command>)>,
    /// The verdict, with the violation of one that is violated.
    pub(crate) reply: MessageReply,
}

/// Returns what `message` comes to in the run of `state` at `now`, by the first verdict of foundations §2.5 that applies.
///
/// A run that has ended keeps nothing of it: its state stays as it ended. In every other case the state holds the message's verdict, a duplicate's too (law L4). One that is admitted takes the message's id, counts at its receive, and makes a token on the receive's `main`, which holds its payload as it came and has the arrival's id; the token makes a tag (machine §4), under which each node of the receive's region gets its firing, and each that is ready there fires. No other tag is looked at: the step before left nothing ready under any (foundations, statement 6), and what this one adds is read under its own tag alone (foundations §2.1).
pub(crate) fn message_arrived(
    graph: &Graph,
    state: &State,
    message: &Message,
    now: Instant,
) -> Judged {
    let admitting = match admitting(graph, state, message) {
        Ok(admitting) => admitting,
        Err(MessageReply::RunEnded) => {
            return Judged {
                taken: None,
                reply: MessageReply::RunEnded,
            };
        }
        Err(refused) => {
            let mut state = state.clone();
            state.messages.push(judged(message, &refused));
            return Judged {
                taken: Some((state, Vec::new())),
                reply: refused,
            };
        }
    };
    let Admitting {
        node,
        receive,
        admitted,
    } = admitting;
    let mut state = state.clone();
    state
        .messages
        .push(judged(message, &MessageReply::Admitted));
    state.taken.insert(Taken::Arrival {
        id: message.id.clone(),
    });
    state.admitted.insert(receive.name().clone(), admitted);
    let tag = tag_made(node.id(), &Name::main(), &arrival_token_id(&message.id));
    state.tokens.push(Token {
        id: TokenId::Arrival(message.id.clone()),
        node: node.id().clone(),
        port: Name::main(),
        tag: tag.clone(),
        payload: message.payload.clone(),
    });
    let region = Region::made_by(graph, node, tag);
    let started = (region.nodes()).map(|node| (region.firing(node), Reached::Pending));
    state.firings.extend(started);
    let commands = fire_under(graph, &mut state, &region, now);
    Judged {
        taken: Some((state, commands)),
        reply: MessageReply::Admitted,
    }
}

/// Returns `message` as the state holds it once it is judged, with the verdict of `reply`.
fn judged(message: &Message, reply: &MessageReply) -> JudgedMessage {
    JudgedMessage {
        id: message.id.clone(),
        verdict: reply.verdict(),
    }
}

/// The receive that admits a message.
struct Admitting<'g> {
    /// Its node.
    node: &'g Node,
    /// The receive.
    receive: &'g Receive,
    /// How many messages it has admitted, with this one.
    admitted: NonZeroU32,
}

/// Returns the receive that admits `message` in the run of `state`, or the verdict that refuses it.
///
/// # Errors
///
/// The first verdict of foundations §2.5, in the page's order, that applies and is not `admitted`: `run_ended`, where the run has ended; `no_receive`, where no receive of `graph` has the name that the message is for; `violated`, where its payload is past a value's bound (bounds §1) or does not pass the receive's `data_schema`, with its violation; `duplicate`, where an arrival of its id was taken, an emission or a message (foundations §2.5); and, where the receive has admitted as many as its cap, `taken` of a cap of 1 and `full` of any other.
fn admitting<'g>(
    graph: &'g Graph,
    state: &State,
    message: &Message,
) -> Result<Admitting<'g>, MessageReply> {
    match state.status {
        Status::Running => {}
        Status::Completed | Status::Failed | Status::Cancelled => {
            return Err(MessageReply::RunEnded);
        }
    }
    let MessageFor::Receive(name) = &message.r#for;
    let (node, receive) = named(graph, name).ok_or(MessageReply::NoReceive)?;
    if let Some(violation) = entered(receive.payload_validator(), &message.payload) {
        return Err(MessageReply::Violated { violation });
    }
    let arrival = Taken::Arrival {
        id: message.id.clone(),
    };
    if state.taken.contains(&arrival) {
        return Err(MessageReply::Duplicate);
    }
    let before = state.admitted.get(name).copied();
    let admitted = before.map_or(NonZeroU32::MIN, |before| before.saturating_add(1));
    if before.is_some_and(|before| before >= receive.cap()) {
        return Err(if receive.cap() == NonZeroU32::MIN {
            MessageReply::Taken
        } else {
            MessageReply::Full
        });
    }
    Ok(Admitting {
        node,
        receive,
        admitted,
    })
}

/// Returns the receive of `graph` that `name` names, with its node, or none where it has no such receive. The check gives each name to one receive (kinds §5).
fn named<'g>(graph: &'g Graph, name: &Name) -> Option<(&'g Node, &'g Receive)> {
    graph.nodes().iter().find_map(|node| match node.shape() {
        Shape::Receive(receive) if receive.name() == name => Some((node, receive)),
        Shape::Receive(_)
        | Shape::Trigger(_)
        | Shape::Transform(_)
        | Shape::Choice(_)
        | Shape::Wait(_)
        | Shape::Effect(_)
        | Shape::Mounted(_) => None,
    })
}
