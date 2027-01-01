// SPDX-License-Identifier: Apache-2.0
//! Each message as a record holds it (record §2.5).

use std::num::NonZeroU64;

use runs::record::Message;
use runs::{Instant, MessageVerdict, Occurrence, State};

/// Returns every message that the run took while it was live, in the order in which the machine took them, as the write numbered `next` holds them, after the step that `occurrence` made at `now`, whose state is `state`, of the run whose messages were `before`.
///
/// The state holds each message's verdict, in that order, and no other occurrence adds one, so the record's messages are those of `before`, each as it was written, and, where the occurrence is a message of which the state holds the verdict, that message, added at `next`. A message that arrives after the run has ended adds nothing (foundations §2.5). One that a receive admitted has no payload here: it is that of the token that the receive emitted.
pub(super) fn written(
    before: &[Message],
    occurrence: &Occurrence,
    state: &State,
    now: Instant,
    next: NonZeroU64,
) -> Vec<Message> {
    let mut messages = before.to_vec();
    if let Occurrence::Message(message) = occurrence
        && let Some(judged) = state.messages.get(before.len())
    {
        messages.push(Message {
            id: judged.id.clone(),
            r#for: message.r#for.clone(),
            sender: message.sender.clone(),
            verdict: judged.verdict,
            at: now,
            payload: (judged.verdict != MessageVerdict::Admitted).then(|| message.payload.clone()),
            changed: next,
        });
    }
    messages
}
