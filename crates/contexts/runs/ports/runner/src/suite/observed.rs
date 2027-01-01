// SPDX-License-Identifier: Apache-2.0
//! What the suite compares of a run that ended (foundations §3), as [`observed`] reads it from what a driver saw: the run's own id written `1` in each key, each instant in a payload written `instant`, and nothing of an error's wording.

use std::collections::BTreeSet;

use graphs::ErrorType;
use runs::record::{Firing, Phase, Status};
use runs::{Command, Instant, MessageFor, MessageReply, MessageVerdict, RunId};
use serde_json::Value;

use super::Ran;

/// What the suite compares of a run.
#[derive(Clone, Debug, PartialEq)]
pub struct Observed {
    /// How the run ended.
    pub run: RunSeen,
    /// Each firing, in the order of its node and then its tag.
    pub firings: Vec<FiringSeen>,
    /// Each token, in the order of its node, its tag and its port.
    pub tokens: Vec<TokenSeen>,
    /// Each message that the record holds, in the order in which the run took them.
    pub messages: Vec<MessageSeen>,
    /// The verdict that each message of the case was answered with, in the order in which the run was handed them.
    pub replies: Vec<MessageVerdict>,
    /// Each command, in its order; none where the driver showed none.
    pub commands: Option<Vec<CommandSeen>>,
}

/// How a run ended: its final status, with its error type where it failed and its output where it completed.
#[derive(Clone, Debug, PartialEq)]
pub enum RunSeen {
    /// It has not ended.
    Running,
    /// It completed, with its output.
    Completed {
        /// Its output.
        output: Value,
    },
    /// It failed, with its error's type.
    Failed {
        /// The type of its error.
        error: ErrorType,
    },
    /// It was asked to stop, and stopped.
    Cancelled,
}

/// A firing: its node, its tag, its phase, and its payload, which is what it was given.
#[derive(Clone, Debug, PartialEq)]
pub struct FiringSeen {
    /// The firing's node.
    pub node: String,
    /// The firing's tag, as the machine writes it.
    pub tag: String,
    /// Its phase.
    pub phase: PhaseSeen,
    /// What it was given: its configuration as the record holds it (record §2.2), where each position that a secret fills holds null, with each text written in an instant's form written `instant`; none for a firing whose work is not done outside the machine.
    pub payload: Option<Value>,
}

/// A firing's phase (foundations §2.3), with the ports that it made active where it succeeded and its error's type where it failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PhaseSeen {
    /// It waits for its work to start.
    Pending,
    /// Its work has started, and has not settled.
    Running,
    /// Its work succeeded.
    Succeeded {
        /// The ports that it made active.
        ports: BTreeSet<String>,
    },
    /// It failed.
    Failed {
        /// The type of its error.
        error: ErrorType,
    },
    /// It did no work, and no in-edge failed.
    Skipped,
    /// It did no work, and an in-edge failed.
    UpstreamFailed,
    /// It was cancelled.
    Cancelled,
}

/// A token: its node, its port, its tag and its payload.
#[derive(Clone, Debug, PartialEq)]
pub struct TokenSeen {
    /// The node that emitted it.
    pub node: String,
    /// The firing's tag.
    pub tag: String,
    /// The port that it was emitted on.
    pub port: String,
    /// What it carries, with each text written in an instant's form (types §2.6) written `instant`.
    pub payload: Value,
}

/// A message that a run's record holds: its id, the receive that it was for, its verdict, and its payload where it was not admitted, since an admitted one's is its token's (record §2.5).
#[derive(Clone, Debug, PartialEq)]
pub struct MessageSeen {
    /// The message's id.
    pub id: String,
    /// The name of the receive that it was for.
    pub receive: String,
    /// Its verdict.
    pub verdict: MessageVerdict,
    /// What it held, where it was not admitted.
    pub payload: Option<Value>,
}

/// A command, of those that this build makes (machine §3), with its key, in which the run's own id is written `1`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandSeen {
    /// `run`: an attempt at a firing's work.
    Run {
        /// Its key.
        key: String,
    },
    /// `cancel`: that a job still at work be told to stop.
    Cancel {
        /// Its key.
        key: String,
    },
    /// `set_timer`.
    SetTimer {
        /// Its key.
        key: String,
    },
    /// `finish`: the run's end.
    Finish {
        /// Its key.
        key: String,
    },
}

/// Returns what the suite compares of `ran`: the observations of its record, the verdict of each message's answer and its commands, with the run's own id written `1` where a key writes it first (machine §4), and each text of a payload that is written in an instant's form written `instant`, since times are not compared: a trigger's `matched_at` and a wait's `resumed_at` are such texts (document §5, kinds §4). A key that is not written as the machine writes one is given as it stands.
#[must_use]
pub fn observed(ran: &Ran) -> Observed {
    let record = &ran.record;
    let mut firings: Vec<FiringSeen> = record.firings.iter().map(firing).collect();
    firings.sort_by(|one, other| (&one.node, &one.tag).cmp(&(&other.node, &other.tag)));
    let mut tokens: Vec<TokenSeen> = (record.tokens.iter())
        .map(|token| TokenSeen {
            node: token.node.0.clone(),
            tag: token.tag.0.clone(),
            port: token.port.0.clone(),
            payload: timeless(&token.payload),
        })
        .collect();
    tokens.sort_by(|one, other| {
        (&one.node, &one.tag, &one.port).cmp(&(&other.node, &other.tag, &other.port))
    });
    let messages = (record.messages.iter())
        .map(|message| {
            let MessageFor::Receive(receive) = &message.r#for;
            MessageSeen {
                id: message.id.0.clone(),
                receive: receive.0.clone(),
                verdict: message.verdict,
                payload: message.payload.clone(),
            }
        })
        .collect();
    let commands = (ran.commands.as_ref()).map(|commands| {
        (commands.iter())
            .map(|command| seen(command, &ran.run))
            .collect()
    });
    Observed {
        run: status(&record.run.status),
        firings,
        tokens,
        messages,
        replies: ran.replies.iter().map(MessageReply::verdict).collect(),
        commands,
    }
}

/// Returns a run's status as the suite compares it: a run that has not ended, `pending` or `running`, is [`RunSeen::Running`].
fn status(status: &Status) -> RunSeen {
    match status {
        Status::Pending | Status::Running => RunSeen::Running,
        Status::Completed {
            output,
            ended_at: _,
        } => RunSeen::Completed {
            output: output.clone(),
        },
        Status::Failed { error, ended_at: _ } => RunSeen::Failed {
            error: error.error_type.clone(),
        },
        Status::Cancelled { ended_at: _ } => RunSeen::Cancelled,
    }
}

/// Returns a firing as the suite compares it.
fn firing(firing: &Firing) -> FiringSeen {
    FiringSeen {
        node: firing.node.0.clone(),
        tag: firing.tag.0.clone(),
        phase: phase(&firing.phase),
        payload: (firing.work.as_ref()).map(|work| timeless(&Value::Object(work.config.clone()))),
    }
}

/// Returns a firing's phase as the suite compares it.
fn phase(phase: &Phase) -> PhaseSeen {
    match phase {
        Phase::Pending => PhaseSeen::Pending,
        Phase::Running { started_at: _ } => PhaseSeen::Running,
        Phase::Succeeded {
            ports,
            started_at: _,
            ended_at: _,
        } => PhaseSeen::Succeeded {
            ports: ports.iter().map(|port| port.0.clone()).collect(),
        },
        Phase::Failed {
            error,
            started_at: _,
            ended_at: _,
        } => PhaseSeen::Failed {
            error: error.error_type.clone(),
        },
        Phase::Skipped => PhaseSeen::Skipped,
        Phase::UpstreamFailed => PhaseSeen::UpstreamFailed,
        Phase::Cancelled {
            started_at: _,
            ended_at: _,
        } => PhaseSeen::Cancelled,
    }
}

/// Returns `command` as the suite compares it, with `run` written `1` in its key.
fn seen(command: &Command, run: &RunId) -> CommandSeen {
    match command {
        Command::Run(attempt) => CommandSeen::Run {
            key: ordinal(&attempt.key.0, run),
        },
        Command::Cancel { key } => CommandSeen::Cancel {
            key: ordinal(&key.0, run),
        },
        Command::SetTimer { key, at: _ } => CommandSeen::SetTimer {
            key: ordinal(&key.0, run),
        },
        Command::Finish { key, ended: _ } => CommandSeen::Finish {
            key: ordinal(&key.0, run),
        },
    }
}

/// Returns `key` with `run` written `1` where the key writes it first, as the machine writes a run's id first in each key of a command, at the head of its first list; else `key` as it stands.
fn ordinal(key: &str, run: &RunId) -> String {
    let Ok(mut parts) = serde_json::from_str::<Value>(key) else {
        return key.to_owned();
    };
    let mut first = &mut parts;
    while let Value::Array(items) = first {
        let Some(head) = items.first_mut() else {
            return key.to_owned();
        };
        first = head;
    }
    if first.as_str() != Some(run.0.as_str()) {
        return key.to_owned();
    }
    *first = Value::from(1);
    parts.to_string()
}

/// Returns `value` with each text that is written in an instant's form written `instant`.
fn timeless(value: &Value) -> Value {
    match value {
        Value::String(text) if text.parse::<Instant>().is_ok() => Value::from("instant"),
        Value::Array(items) => Value::Array(items.iter().map(timeless).collect()),
        Value::Object(members) => Value::Object(
            (members.iter())
                .map(|(name, member)| (name.clone(), timeless(member)))
                .collect(),
        ),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => value.clone(),
    }
}
