// SPDX-License-Identifier: Apache-2.0
//! How the server carries a message to a run's program (Temporal runner §3): as an update of Temporal's, whose sender waits to be answered with what the machine made of it. It is sent to the program by its id, and waited for as long as a server holds a request (API §6).
//!
//! The update goes without an id of the runner's, so that Temporal's library gives it a random one: Temporal keeps one answer for an id, and a message that is sent again is judged anew, and not answered as it was before.

use std::fmt::{self, Display, Formatter};

use access::Space;
use runs::{Message, MessageReply, MessageVerdict, RunId, Violation, WaitSeconds};
use serde_json::Value;
use temporalio_client::errors::WorkflowUpdateError;
use temporalio_client::tonic::Code;
use temporalio_client::{
    Client, UntypedUpdate, WorkflowDescribeOptions, WorkflowExecuteUpdateOptions,
    WorkflowExecutionStatus, WorkflowHandle,
};
use temporalio_common::UntypedWorkflow;
use temporalio_common::data_converters::RawValue;
use tokio::time::error::Elapsed;
use tokio::time::timeout;

use crate::ProgramId;
use crate::crossing::{raw, read};
use crate::program::MESSAGE;

/// Why a message was not served: the server has no verdict of its run's program on it. No program took it where the serving has not connected, where it cannot be written, and where Temporal has no program of the run's; in each other case the program may have taken it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Unserved {
    /// The serving has not connected to Temporal.
    NotConnected,
    /// The message holds a number that no finite double holds.
    Unwritten,
    /// Temporal has no program of the run's id, live or ended.
    NoProgram,
    /// Temporal failed the update, as where the program ended before it answered.
    Failed,
    /// What the program answered is no reply, as the `null` with which it answers what it cannot read as a message.
    Unread,
    /// Temporal did not take the update or did not give its answer, for the cause that its status names, as where too many of the program's updates are open.
    Refused(Code),
    /// Temporal's library did not send the update, or did not read its answer.
    Unsent,
    /// No answer came within the time for which a server holds a request.
    Late,
}

impl Display for Unserved {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotConnected => formatter.write_str("the serving has not connected to Temporal"),
            Self::Unwritten => formatter.write_str("it cannot be written"),
            Self::NoProgram => formatter.write_str("Temporal has no program of the run's"),
            Self::Failed => formatter.write_str("Temporal failed its update"),
            Self::Unread => formatter.write_str("the run's program answered with no verdict"),
            Self::Refused(code) => write!(formatter, "Temporal answers {code:?}"),
            Self::Unsent => formatter.write_str("Temporal's client did not carry it"),
            Self::Late => write!(
                formatter,
                "the run's program did not answer within {} s",
                WaitSeconds::MOST.seconds()
            ),
        }
    }
}

/// Carries `message` through `client` to the program of the run `run` of `space`, and returns what it answers: what the machine made of the message, or `run_ended` where Temporal says that the program has ended.
///
/// # Errors
///
/// Why it was not served: [`Unserved::Late`] at the latest once [`WaitSeconds::MOST`] has passed, whatever Temporal's library waits for.
pub(super) async fn answered(
    client: &Client,
    space: &Space,
    run: &RunId,
    message: &Message,
) -> Result<MessageReply, Unserved> {
    let written = serde_json::to_value(message).map_err(|_| Unserved::Unwritten)?;
    let given = raw(&written).map_err(|_| Unserved::Unwritten)?;
    let id = ProgramId::of(space, run).as_str().to_owned();
    let program = client.get_workflow_handle::<UntypedWorkflow>(id);
    timeout(WaitSeconds::MOST.duration(), carried(&program, given))
        .await
        .map_err(|_: Elapsed| Unserved::Late)?
}

/// Sends `given` to `program` as the argument of the update `kinegraph.message`, and returns what the program answers. An update that Temporal fails, or of which it finds no program, may be one of a program that has ended, so the program is then described: Temporal says both alike.
async fn carried(
    program: &WorkflowHandle<Client, UntypedWorkflow>,
    given: RawValue,
) -> Result<MessageReply, Unserved> {
    let update = UntypedUpdate::<UntypedWorkflow>::new(MESSAGE);
    let options = WorkflowExecuteUpdateOptions::default();
    let why = match program.execute_update(update, given, options).await {
        Ok(answer) => return reply_of(&answer).ok_or(Unserved::Unread),
        Err(WorkflowUpdateError::NotFound(_)) => Unserved::NoProgram,
        Err(WorkflowUpdateError::Failed(_)) => Unserved::Failed,
        Err(WorkflowUpdateError::Rpc(status)) => return Err(Unserved::Refused(status.code())),
        Err(_) => return Err(Unserved::Unsent),
    };
    let described = program.describe(WorkflowDescribeOptions::default()).await;
    if described.is_ok_and(|described| has_ended(described.status())) {
        Ok(MessageReply::RunEnded)
    } else {
        Err(why)
    }
}

/// Returns whether `status` is that of a program that has ended.
const fn has_ended(status: WorkflowExecutionStatus) -> bool {
    matches!(
        status,
        WorkflowExecutionStatus::Completed
            | WorkflowExecutionStatus::Failed
            | WorkflowExecutionStatus::Canceled
            | WorkflowExecutionStatus::Terminated
            | WorkflowExecutionStatus::TimedOut
    )
}

/// Returns what a run's program answered a message with in `answer`, as [`MessageReply`] is written, or none where it is no such answer.
fn reply_of(answer: &RawValue) -> Option<MessageReply> {
    let answer: Value = read(answer).ok()?;
    let verdict: MessageVerdict = serde_json::from_value(answer.get("verdict")?.clone()).ok()?;
    Some(match verdict {
        MessageVerdict::RunEnded => MessageReply::RunEnded,
        MessageVerdict::NoReceive => MessageReply::NoReceive,
        MessageVerdict::Violated => {
            let violation = serde_json::from_value::<Violation>(answer.get("violation")?.clone());
            MessageReply::Violated {
                violation: violation.ok()?,
            }
        }
        MessageVerdict::Duplicate => MessageReply::Duplicate,
        MessageVerdict::Taken => MessageReply::Taken,
        MessageVerdict::Full => MessageReply::Full,
        MessageVerdict::Admitted => MessageReply::Admitted,
    })
}

#[cfg(test)]
mod tests {
    use runs::{Found, MessageReply, Pointer, Violation};
    use serde_json::{Value, json};

    use super::reply_of;
    use crate::crossing::raw;

    /// What a run's program answers a message with is read back as the reply that it is, each of the seven (foundations §2.5), and what is none is not read as one.
    ///
    /// Scenario: each reply is written as the port writes it, and read back; and then the `null` with which the program answers what it cannot read as a message, a text, an object with no verdict, one of a verdict that there is not, and a `violated` with no violation.
    ///
    /// Expected behavior:
    /// - each reply is read back as it was written, `violated` with its violation;
    /// - none of the five others is read.
    ///
    /// It breaks where one verdict is read as another, such as `duplicate` as `taken`, and where `null` is read as a reply.
    #[test]
    fn each_reply_is_read_back_as_the_program_writes_it() {
        let violation = Violation {
            at: Pointer::root().key("order"),
            expected: "string".to_owned(),
            found: Found::Number,
        };
        let replies = [
            MessageReply::RunEnded,
            MessageReply::NoReceive,
            MessageReply::Violated { violation },
            MessageReply::Duplicate,
            MessageReply::Taken,
            MessageReply::Full,
            MessageReply::Admitted,
        ];
        for reply in replies {
            let written = raw(&serde_json::to_value(&reply).unwrap()).unwrap();
            assert_eq!(reply_of(&written), Some(reply));
        }
        let none: [Value; 5] = [
            Value::Null,
            json!("admitted"),
            json!({}),
            json!({"verdict": "lost"}),
            json!({"verdict": "violated"}),
        ];
        for answer in none {
            assert_eq!(reply_of(&raw(&answer).unwrap()), None, "{answer}");
        }
    }
}
