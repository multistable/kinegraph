// SPDX-License-Identifier: Apache-2.0
//! The clause of a message: it is recorded whole as the run's next occurrence, whatever its id, for the run of its space alone.

use access::Space;
use graphs::Name;
use kept_runs::KeptRuns;
use runs::{ArrivalId, Message, MessageFor, Occurrence, Sender};
use serde_json::json;

use super::held::{answers, built};
use super::{Broken, Clause, holds, settles, started, stepped};
use crate::walking::{Kit, Walk};
use crate::{KeptLiveRuns, NotRecorded};

/// Returns the message of the id `id`, for a receive that no document of the suite has, whose payload holds a text past ASCII with a character that no text of some stores holds, a number with a fraction, a null and a list.
pub(super) fn sent(id: &str) -> Message {
    Message {
        id: ArrivalId(id.to_owned()),
        r#for: MessageFor::Receive(Name("nudge".to_owned())),
        sender: Sender::Principal("billing".to_owned()),
        payload: json!({"said": "caf\u{e9} \u{0}", "amount": 12.5, "none": null, "of": [1, true]}),
    }
}

/// Records `message` of `walk`'s run at `at`, holds that it was recorded as the run's next occurrence, and notes it.
async fn messaged(
    adapter: &impl KeptLiveRuns,
    walk: &mut Walk<'_>,
    message: &Message,
    at: runs::Instant,
) -> Result<(), Broken> {
    let clause = Clause::Message;
    let answer = (adapter.record_message(&walk.space, &walk.run, message, at)).await;
    walk.recorded(Occurrence::Message(message.clone()), at);
    let number = built(walk.occurrences().recorded.last(), clause)?.number;
    answers(answer, &Ok(number), clause)
}

/// Holds the messages of one run, between two settlements, to [`Clause::Message`], beside a run of its id in another space, and a message of a run that the other space alone keeps.
///
/// Two runs of one id, of the suite's own document, are started, one in each space, and the first is stepped, which opens its two attempts. A second in, the settlement of the first attempt is recorded, and a message; another second in, the same message again, and the settlement of the second attempt: five occurrences with the start's, each under its own number, and the other space's run stands as it was started. Four steps take the four, and the run's record is the walk's. Then a run is sent a message before any step of it, as [`before_any_step`] says; and a message names, in the first space, a run that the other alone keeps.
pub(super) async fn message<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    other: &Space,
    kit: &Kit,
) -> Result<(), Broken> {
    let clause = Clause::Message;
    let at = |seconds| kit.at(17, seconds);
    let twin = built(Walk::start(&kit.both, other, "message", at(0)), clause)?;
    started(adapter, &twin, clause).await?;
    let mut walk = built(Walk::start(&kit.both, space, "message", at(0)), clause)?;
    started(adapter, &walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    let (refund, again) = (("refund", &kit.no_worker), ("again", &kit.no_worker));
    settles(adapter, &mut walk, refund, at(1), clause).await?;
    let told = sent("m1");
    messaged(adapter, &mut walk, &told, at(1)).await?;
    messaged(adapter, &mut walk, &told, at(2)).await?;
    settles(adapter, &mut walk, again, at(2), clause).await?;
    holds(adapter, &walk, clause).await?;
    holds(adapter, &twin, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    holds(adapter, &walk, clause).await?;
    before_any_step(adapter, space, kit).await?;

    let elsewhere = Walk::start(&kit.both, other, "message-elsewhere", at(0));
    let elsewhere = built(elsewhere, clause)?;
    started(adapter, &elsewhere, clause).await?;
    let recorded = adapter.record_message(space, &elsewhere.run, &told, at(3));
    answers(recorded.await, &Err(NotRecorded::NotKept), clause)?;
    holds(adapter, &elsewhere, clause).await
}

/// Holds a message of a run that was started and not stepped to [`Clause::Message`].
///
/// A run of the suite's own document is started in `space`, and a second in, before any step of it, a message is recorded: the run has two occurrences, of which none is taken. Two steps take the two, and the run's record is the walk's.
async fn before_any_step<A: KeptRuns + KeptLiveRuns>(
    adapter: &A,
    space: &Space,
    kit: &Kit,
) -> Result<(), Broken> {
    let clause = Clause::Message;
    let walk = Walk::start(&kit.both, space, "message-before-any-step", kit.at(17, 0));
    let mut walk = built(walk, clause)?;
    started(adapter, &walk, clause).await?;
    messaged(adapter, &mut walk, &sent("m1"), kit.at(17, 1)).await?;
    holds(adapter, &walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    stepped(adapter, &mut walk, clause).await?;
    holds(adapter, &walk, clause).await
}
