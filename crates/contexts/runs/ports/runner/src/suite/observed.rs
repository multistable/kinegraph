// SPDX-License-Identifier: Apache-2.0
//! What the suite compares of a run that ended (foundations §3), as [`observed`] reads it from what a driver saw: the run's own id written `1` in each key, each instant in a payload written `instant`, and nothing of an error's wording.

use std::collections::BTreeSet;

use runs::record::{Phase, Status};
use runs::{Command, Instant, RunId};
use serde_json::Value;

use super::Ran;

/// What the suite compares of a run.
#[derive(Clone, Debug, PartialEq)]
pub struct Observed {
    /// How the run ended.
    pub run: RunSeen,
    /// Each firing.
    pub firings: BTreeSet<FiringSeen>,
    /// Each token, in the order of its node, its tag and its port.
    pub tokens: Vec<TokenSeen>,
    /// Each command, in its order; none where the driver showed none.
    pub commands: Option<Vec<CommandSeen>>,
}

/// How a run ended: its final status, its error type and its output.
#[derive(Clone, Debug, PartialEq)]
pub struct RunSeen {
    /// Its status, as the record writes it.
    pub status: &'static str,
    /// The type of its error, where it failed.
    pub error: Option<String>,
    /// Its output, where it completed.
    pub output: Option<Value>,
}

/// A firing: its node, its tag, its phase and the ports that it made active.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FiringSeen {
    /// The firing's node.
    pub node: String,
    /// The firing's tag, as the machine writes it.
    pub tag: String,
    /// Its phase, as the record writes it.
    pub phase: &'static str,
    /// The ports that it made active, which only a firing that succeeded has.
    pub ports: BTreeSet<String>,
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

/// A command: what it asks for and its key, with the run's own id written `1`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandSeen {
    /// What it asks for, as machine §3 names it.
    pub command: &'static str,
    /// Its key.
    pub key: String,
}

/// Returns what the suite compares of `ran`: the observations of its record and its commands, with the run's own id written `1` where a key writes it first (machine §4), and each text of a payload that is written in an instant's form written `instant`, since times are not compared: a trigger's `matched_at` and a wait's `resumed_at` are such texts (document §5, kinds §4). A key that is not written as the machine writes one is given as it stands.
#[must_use]
pub fn observed(ran: &Ran) -> Observed {
    let record = &ran.record;
    let firings = (record.firings.iter())
        .map(|firing| {
            let (phase, ports) = phase(&firing.phase);
            FiringSeen {
                node: firing.node.0.clone(),
                tag: firing.tag.0.clone(),
                phase,
                ports,
            }
        })
        .collect();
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
    let commands = (ran.commands.as_ref()).map(|commands| {
        (commands.iter())
            .map(|command| seen(command, &ran.run))
            .collect()
    });
    Observed {
        run: status(&record.run.status),
        firings,
        tokens,
        commands,
    }
}

/// Returns a run's status as the suite compares it.
fn status(status: &Status) -> RunSeen {
    match status {
        Status::Running => RunSeen {
            status: "running",
            error: None,
            output: None,
        },
        Status::Completed {
            output,
            ended_at: _,
        } => RunSeen {
            status: "completed",
            error: None,
            output: Some(output.clone()),
        },
        Status::Failed { error, ended_at: _ } => RunSeen {
            status: "failed",
            error: Some(error.error_type.0.clone()),
            output: None,
        },
        Status::Cancelled { ended_at: _ } => RunSeen {
            status: "cancelled",
            error: None,
            output: None,
        },
    }
}

/// Returns a firing's phase as the record writes it, and the ports that it made active.
fn phase(phase: &Phase) -> (&'static str, BTreeSet<String>) {
    match phase {
        Phase::Pending => ("pending", BTreeSet::new()),
        Phase::Running { started_at: _ } => ("running", BTreeSet::new()),
        Phase::Succeeded {
            ports,
            started_at: _,
            ended_at: _,
        } => (
            "succeeded",
            ports.iter().map(|port| port.0.clone()).collect(),
        ),
        Phase::Failed {
            error: _,
            started_at: _,
            ended_at: _,
        } => ("failed", BTreeSet::new()),
        Phase::Skipped => ("skipped", BTreeSet::new()),
        Phase::UpstreamFailed => ("upstream_failed", BTreeSet::new()),
        Phase::Cancelled {
            started_at: _,
            ended_at: _,
        } => ("cancelled", BTreeSet::new()),
    }
}

/// Returns `command` as the suite compares it, with `run` written `1` in its key.
fn seen(command: &Command, run: &RunId) -> CommandSeen {
    let (command, key) = match command {
        Command::Run(attempt) => ("run", &attempt.key.0),
        Command::SetTimer { key, at: _ } => ("set_timer", &key.0),
        Command::Finish { key, ended: _ } => ("finish", &key.0),
    };
    CommandSeen {
        command,
        key: ordinal(key, run),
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
