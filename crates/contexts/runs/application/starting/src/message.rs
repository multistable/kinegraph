// SPDX-License-Identifier: Apache-2.0
//! [`message`]: a message for a run, handed to the runner and answered by what the machine made of it (API §7.1, foundations §2.5).

use access::Space;
use kept_runs::KeptRuns;
use runner::{NotAnswered, Runner};
use runs::record::Record;
use runs::{Message, MessageBody, MessageFor, MessageReply, Sender};

use crate::NotReplied;
use crate::read::parts;

/// Returns the reply of runs' `message` to `body` in `space`, which the principal named `sender` asks (API §7.1): what the machine made of the message, by the first verdict of foundations §2.5 that applies.
///
/// The run's record is read from `kept`. A run that it shows ended is answered `run_ended`, and `runner` is not asked. Any other message is handed to `runner`, and its answer is the reply, `run_ended` too where the run ends between the two. Whoever asks has held the payload to a value's bound (bounds §1), so no bound is judged here.
///
/// # Errors
///
/// [`NotReplied::NotFound`] where `kept` keeps no run of the id in the space; [`NotReplied::Unavailable`] and [`NotReplied::Unreadable`] as `kept` and `runner` answer, where a message that the runner was handed may have been taken; and [`NotReplied::Unreadable`] where the run's record is not one that this build reads.
pub async fn message(
    kept: &impl KeptRuns,
    runner: &impl Runner,
    space: &Space,
    sender: &str,
    body: MessageBody,
) -> Result<MessageReply, NotReplied> {
    let MessageBody {
        run,
        id,
        receive,
        payload,
    } = body;
    let kept_parts = parts(kept, space, &run, None).await?;
    let record = Record::from_parts(kept_parts.number, &kept_parts.parts)
        .map_err(|_| NotReplied::Unreadable)?;
    if record.run.status.has_ended() {
        return Ok(MessageReply::RunEnded);
    }
    let message = Message {
        id,
        r#for: MessageFor::Receive(receive),
        payload,
        sender: Sender::Principal(sender.to_owned()),
    };
    (runner.message(space, &run, message).await).map_err(|not_answered| match not_answered {
        NotAnswered::Unavailable => NotReplied::Unavailable,
        NotAnswered::Unreadable => NotReplied::Unreadable,
    })
}
