// SPDX-License-Identifier: Apache-2.0
//! [`message`]: a message for a run, handed to the runner and answered by what the machine made of it (API §7.1, foundations §2.5).

use access::Space;
use check::{Graph, Shape};
use deploying::NotChecked;
use graphs::Name;
use kept_deployments::KeptDeployments;
use kept_runs::KeptRuns;
use machine::past_the_bound;
use runner::{NotAnswered, Runner};
use runs::record::{Record, Run};
use runs::{Message, MessageBody, MessageFor, MessageReply, Sender, Violation};

use crate::read::parts;
use crate::{CheckedGraphs, NotReplied, not_given};

/// Returns the reply of runs' `message` to `body` in `space`, which the principal named `sender` asks (API §7.1): what the machine made of the message, by the first verdict of foundations §2.5 that applies.
///
/// The run's record is read from `kept`. A run that it shows ended is answered `run_ended`, and `runner` is not asked. A payload past a value's bound (bounds §1) does not pass any receive's schema, and it is handed to no runner, so nothing of it is kept: where the run's revision has a receive of the name, by its graph from `graphs`, it is `violated`, and `no_receive` where it has none. Any other message is handed to `runner`, and its answer is the reply, `run_ended` too where the run ends between the two.
///
/// # Errors
///
/// [`NotReplied::NotFound`] where `kept` keeps no run of the id in the space; [`NotReplied::Unavailable`] and [`NotReplied::Unreadable`] as `kept` and `runner` answer, where a message that the runner was handed may have been taken; [`NotReplied::Unreadable`] where the run's record is not one that this build reads; and, of a payload past the bound alone, as the graph is not given: [`NotReplied::Unavailable`] where `deployments` did not serve it, and [`NotReplied::Unreadable`] where the revision is not kept as it was, or this build's check refuses it, each of which is logged.
pub async fn message(
    kept: &impl KeptRuns,
    deployments: &impl KeptDeployments,
    graphs: &CheckedGraphs,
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
    if let Some(violation) = past_the_bound(&payload) {
        return past(deployments, graphs, space, &record.run, &receive, violation).await;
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

/// Returns the verdict of a message for the receive `receive` of the live run `run` of `space` whose payload is past a value's bound, as `violation` says: `violated` where the run's revision has the receive, and `no_receive`, which comes before it, where it has none.
async fn past(
    deployments: &impl KeptDeployments,
    graphs: &CheckedGraphs,
    space: &Space,
    run: &Run,
    receive: &Name,
    violation: Violation,
) -> Result<MessageReply, NotReplied> {
    let graph = (graphs
        .graph(deployments, space, &run.workflow, &run.revision)
        .await)
        .map_err(|not_checked| {
            log::warn!(
                "a message for the run {} of the space {} is not answered: {}",
                run.run.0,
                space.as_str(),
                not_given(&run.revision, &not_checked)
            );
            match not_checked {
                NotChecked::Unavailable => NotReplied::Unavailable,
                NotChecked::NotFound | NotChecked::Unreadable | NotChecked::Refused(_) => {
                    NotReplied::Unreadable
                }
            }
        })?;
    Ok(if offers(&graph, receive) {
        MessageReply::Violated { violation }
    } else {
        MessageReply::NoReceive
    })
}

/// Returns whether `graph` has a receive of the name `receive`.
fn offers(graph: &Graph, receive: &Name) -> bool {
    (graph.nodes().iter())
        .any(|node| matches!(node.shape(), Shape::Receive(found) if found.name() == receive))
}
