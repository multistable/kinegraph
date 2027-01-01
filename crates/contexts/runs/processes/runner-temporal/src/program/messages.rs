// SPDX-License-Identifier: Apache-2.0
//! The messages that a run's program is handed, each by an update of Temporal's, whose sender waits to be answered with what the machine made of it (Temporal runner §3).
//!
//! Temporal's library runs the handler of each update beside the program, and polls the handlers of a task before the program: each keeps its message among what the program was handed, under a number of its own, and waits for the answer to that number. The library runs the handler of each signal of a task before it polls any update's, so the program takes the messages of a task after its signals, and before what ends of what is open, each in the order in which Temporal handed them; a program that is carried on from its history takes them so again. It answers a message in the task in which it takes it, once its step's commands are issued.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use access::Space;
use runs::{Message, MessageReply, Occurrence, RunId};
use temporalio_common::data_converters::RawValue;
use temporalio_sdk::{WaitConditionOptions, WorkflowCancellationToken, WorkflowContext};

use super::asking::raw_of;
use super::carried::Carried;
use super::{Handed, Program, says};
use crate::crossing::read;
use crate::untaken::Untaken;

/// The name of the update by which a run's program is handed a message: `kinegraph.message`.
pub(crate) const MESSAGE: &str = "kinegraph.message";

/// What the program answers a message with: what the machine made of it, or that it cannot be read.
pub(super) type Answer = Result<MessageReply, NoMessage>;

/// That the argument of an update cannot be read as a message: the update fails with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct NoMessage;

impl Display for NoMessage {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("the message cannot be read")
    }
}

impl Error for NoMessage {}

/// A message that a run's program was handed, as Temporal handed it.
pub(super) struct Sent {
    /// Its number among the messages that the program was handed, by which it is answered.
    number: u64,
    /// The argument of its update.
    given: RawValue,
}

impl Sent {
    /// Returns the message, or none where the argument is not one value that is a message as a run's occurrence writes it.
    fn read(&self) -> Option<Message> {
        serde_json::from_value(read(&self.given).ok()?).ok()
    }

    /// Answers it with `answer`, which its update's handler gives its sender.
    fn answer(&self, ctx: &WorkflowContext<Program>, answer: Answer) {
        ctx.state_mut(|program| program.answers.insert(self.number, answer));
    }
}

/// Keeps the message that `given`, an update's argument, holds, until the program `ctx` takes it, and returns what the program answers it with, as [`MessageReply`] is written. Temporal's request that the program be cancelled does not end the wait.
///
/// # Errors
///
/// Where `given` is no message: nothing was taken.
pub(super) async fn answered(
    ctx: &WorkflowContext<Program>,
    given: RawValue,
) -> Result<RawValue, NoMessage> {
    let number = ctx.state_mut(|program| {
        let number = program.sent;
        program.sent = number.saturating_add(1);
        (program.handed).push_back(Handed::Message(Sent { number, given }));
        number
    });
    // Its cancellation is its own, which nothing cancels, so the wait ends by its condition alone.
    let _ = ctx
        .wait_condition_with_options(|program| program.answers.contains_key(&number), own())
        .await;
    let answer = ctx.state_mut(|program| program.answers.remove(&number));
    let reply = answer.unwrap_or(Err(NoMessage))?;
    Ok(raw_of(&serde_json::to_value(reply).unwrap_or_default()))
}

/// Answers each message that the program `ctx` of the run `run` of `space` was handed, as [`over`] does, until each of its updates is answered: what a program that carries no run, since the store keeps no such start, does before it ends (Temporal runner §8). A signal changes nothing of it.
pub(super) async fn all_over(ctx: &WorkflowContext<Program>, space: &Space, run: &RunId) {
    loop {
        while let Some(handed) = ctx.state_mut(|program| program.handed.pop_front()) {
            match handed {
                Handed::Message(sent) => over(ctx, space, run, &sent),
                Handed::Signal(_) => {}
            }
        }
        if ctx.all_handlers_finished() {
            return;
        }
        let waits = |program: &Program| !program.handed.is_empty() || ctx.all_handlers_finished();
        // Its cancellation is its own, which nothing cancels, so the wait ends by its condition alone.
        let _ = ctx.wait_condition_with_options(waits, own()).await;
    }
}

/// Answers `sent`, a message for the run `run` of `space`, which takes nothing more, with `run_ended` (foundations §2.5), and one that cannot be read as [`unread`] does.
pub(super) fn over(ctx: &WorkflowContext<Program>, space: &Space, run: &RunId, sent: &Sent) {
    match sent.read() {
        Some(_) => sent.answer(ctx, Ok(MessageReply::RunEnded)),
        None => unread(ctx, space, run, sent),
    }
}

/// Fails the update of `sent`, which cannot be read as a message: the server's own runner wrote it, so the server says so at `error`, with nothing of what it holds, and nothing of the run `run` of `space` changes.
fn unread(ctx: &WorkflowContext<Program>, space: &Space, run: &RunId, sent: &Sent) {
    let what = format!("takes nothing of an update `{MESSAGE}`: it cannot be read");
    says(ctx, space, run, &what);
    sent.answer(ctx, Err(NoMessage));
}

/// Returns the options of a wait of the program's whose cancellation is its own, which Temporal's request that the program be cancelled does not reach.
fn own() -> WaitConditionOptions {
    WaitConditionOptions::builder()
        .cancellation_token(WorkflowCancellationToken::new())
        .build()
}

impl Carried {
    /// Takes `sent`: makes the step of its message, answers it with what the step made of it, once the step's commands are issued, and returns whether the step ended the run. One that cannot be read makes no step, and is answered as [`unread`] does.
    ///
    /// # Errors
    ///
    /// Where the machine refuses the message, or Temporal gives no time for it: it is then not answered, and Temporal hands it again with the program's task.
    pub(super) fn message(&mut self, sent: &Sent) -> Result<bool, Untaken> {
        let Some(message) = sent.read() else {
            unread(&self.ctx, &self.space, &self.run, sent);
            return Ok(false);
        };
        let now = self.now()?;
        let stepped = self.take(&Occurrence::Message(message), now)?;
        let reply = stepped.message.ok_or(Untaken::Refused)?;
        sent.answer(&self.ctx, Ok(reply));
        Ok(stepped.ends)
    }
}
