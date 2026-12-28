// SPDX-License-Identifier: Apache-2.0
//! The events of `dev` beside `ready`, `heartbeat` and `end` (project §5): `checked`, `deployed`, `reloaded` and `refused`, which a change gives, and `worker` and `said`, which a worker's program gives. Each holds `untrusted` where the leaf's description states it, and `dev`'s does (command line §11).
//!
//! Each is written as the page's table gives its members, in that order, after `event` and `untrusted`, and its case of the line's schema states them so. `checked` holds what `document_refused` holds, and `refused` the `error` and the `fix` of a refusal's line: a leaf bounds them as the line of that refusal is bounded, before it makes the event.

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use graphs::Finding;
use number::MOST_AGREED;
use schemars::SchemaGenerator;
use serde::Serialize;
use serde::ser::{Error as _, SerializeMap};
use serde_json::{Value, json};

use super::EventName;
use crate::DocumentRefused;
use crate::line::asked::NextAction;
use crate::line::printed::Written;
use crate::line::said::LineError;
use crate::line::schema::LineErrorSchema;

/// `checked`: the check of a change is done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedEvent {
    /// Whether the leaf's events hold content that a run, a delivery or an upkeep carried (command line §11).
    pub untrusted: bool,
    /// How many findings there are, and as many of them as fit, as `document_refused` holds them: a count of 0 and no finding where there is none.
    pub found: DocumentRefused,
}

/// `deployed`: a deployment of a change is made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeployedEvent {
    /// Whether the leaf's events hold content that a run, a delivery or an upkeep carried (command line §11).
    pub untrusted: bool,
    /// The deployment's number.
    pub number: NonZeroU32,
    /// Its changes, or what stands in their place where they do not fit an event.
    pub deployed: Deployed,
}

/// What `deployed` holds of a deployment's changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Deployed {
    /// `changes`, as `deploy` replies (API §7.2).
    Changes(Vec<Value>),
    /// The deployment past an event's bound (command line §10): `counts` in place of `changes`, as `releases deploy` gives one past the bound, and `read`, the next action that reads it whole.
    Cut {
        /// How many of its changes are of each `change`, by the word as the reply writes it.
        counts: BTreeMap<String, u64>,
        /// The invocation of `releases deployment` that reads the deployment whole.
        read: NextAction,
    },
}

/// `reloaded`: the workers' programs that a change ended are started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReloadedEvent {
    /// Whether the leaf's events hold content that a run, a delivery or an upkeep carried (command line §11).
    pub untrusted: bool,
    /// How many programs were started.
    pub workers: u32,
}

/// `refused`: a step of a change is refused, otherwise than for a finding of a document, or the plan of its deployment is a refusal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefusedEvent {
    /// Whether the leaf's events hold content that a run, a delivery or an upkeep carried (command line §11).
    pub untrusted: bool,
    /// The refusal's `error`, as its line holds it.
    pub error: LineError,
    /// The refusal's `fix`, as its line holds it.
    pub fix: String,
}

/// `worker`: a worker's program ended by itself, or the system could not start it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkerEvent {
    /// Whether the leaf's events hold content that a run, a delivery or an upkeep carried (command line §11).
    pub untrusted: bool,
    /// The program's place in the list of the project file, counted from 1.
    pub worker: NonZeroU32,
    /// The status that it ended with, where it ended with one: none where a signal ended it, or the system could not start it. The system's 32 bits are read as a whole number from 0.
    pub status: Option<u32>,
}

/// `said`: a worker's program wrote a line on one of its streams.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaidEvent {
    /// Whether the leaf's events hold content that a run, a delivery or an upkeep carried (command line §11).
    pub untrusted: bool,
    /// The program's place in the list of the project file, counted from 1.
    pub worker: NonZeroU32,
    /// The stream that it wrote the line on.
    pub stream: SaidStream,
    /// The line without its line feed, read as UTF-8 with U+FFFD for what is not; or as many of its first characters as let the event fit.
    pub text: String,
    /// Whether `text` holds the line's first characters alone, since the event that held the whole line would be past the bound of an event.
    pub text_cut: bool,
}

/// The stream of a worker's program that a line was written on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum SaidStream {
    /// Its standard output.
    #[serde(rename = "out")]
    Out,
    /// Its standard error.
    #[serde(rename = "err")]
    Err,
}

/// One of `dev`'s events beside `ready`, `heartbeat` and `end`, borrowed to be written.
pub(super) enum DevEvent<'a> {
    /// `checked`.
    Checked(&'a CheckedEvent),
    /// `deployed`.
    Deployed(&'a DeployedEvent),
    /// `reloaded`.
    Reloaded(&'a ReloadedEvent),
    /// `refused`.
    Refused(&'a RefusedEvent),
    /// `worker`.
    Worker(&'a WorkerEvent),
    /// `said`.
    Said(&'a SaidEvent),
}

impl DevEvent<'_> {
    /// Returns whether the event holds `untrusted`.
    const fn untrusted(&self) -> bool {
        match self {
            Self::Checked(event) => event.untrusted,
            Self::Deployed(event) => event.untrusted,
            Self::Reloaded(event) => event.untrusted,
            Self::Refused(event) => event.untrusted,
            Self::Worker(event) => event.untrusted,
            Self::Said(event) => event.untrusted,
        }
    }

    /// Writes the event's members after `event`: `untrusted` where it holds it, then those of the page's table, in its order.
    pub(super) fn members<M: SerializeMap>(&self, event: &mut M) -> Result<(), M::Error> {
        if self.untrusted() {
            event.serialize_entry("untrusted", &true)?;
        }
        match self {
            Self::Checked(CheckedEvent {
                untrusted: _,
                found,
            }) => {
                let Ok(Value::Object(members)) = serde_json::to_value(found) else {
                    return Err(M::Error::custom("what `checked` holds is no object"));
                };
                for (name, value) in &members {
                    event.serialize_entry(name, value)?;
                }
            }
            Self::Deployed(DeployedEvent {
                untrusted: _,
                number,
                deployed,
            }) => {
                event.serialize_entry("number", number)?;
                match deployed {
                    Deployed::Changes(changes) => event.serialize_entry("changes", changes)?,
                    Deployed::Cut { counts, read } => {
                        event.serialize_entry("counts", counts)?;
                        event.serialize_entry("read", read)?;
                    }
                }
            }
            Self::Reloaded(ReloadedEvent {
                untrusted: _,
                workers,
            }) => event.serialize_entry("workers", workers)?,
            Self::Refused(RefusedEvent {
                untrusted: _,
                error,
                fix,
            }) => {
                event.serialize_entry("error", &Written(error))?;
                event.serialize_entry("fix", fix)?;
            }
            Self::Worker(WorkerEvent {
                untrusted: _,
                worker,
                status,
            }) => {
                event.serialize_entry("worker", worker)?;
                if let Some(status) = status {
                    event.serialize_entry("status", status)?;
                }
            }
            Self::Said(said) => {
                event.serialize_entry("worker", &said.worker)?;
                event.serialize_entry("stream", &said.stream)?;
                event.serialize_entry("text", &said.text)?;
                if said.text_cut {
                    event.serialize_entry("text_cut", &true)?;
                }
            }
        }
        Ok(())
    }
}

/// Returns the cases of the line's schema of `dev`'s six events, in the page's order, each with `untrusted` as `untrusted` states it.
pub(super) fn cases(generator: &mut SchemaGenerator, untrusted: &Value) -> [Value; 6] {
    let worker = json!({"type": "integer", "minimum": 1, "maximum": u32::MAX, "description": "The program's place in the list of the project file, counted from 1."});
    let next_action = generator.subschema_for::<NextAction>();
    [
        json!({
            "description": EventName::Checked.description(),
            "properties": {
                "event": {"const": "checked"},
                "untrusted": untrusted,
                "count": {"type": "integer", "minimum": 0, "maximum": u32::MAX, "description": "How many findings there are."},
                "findings": {"type": "array", "items": generator.subschema_for::<Finding>(), "description": "As many as fit (command line §10), in the check's order."},
            },
            "required": ["event", "count", "findings"],
        }),
        json!({
            "description": EventName::Deployed.description(),
            "properties": {
                "event": {"const": "deployed"},
                "untrusted": untrusted,
                "number": {"type": "integer", "minimum": 1, "maximum": u32::MAX, "description": "The deployment's number."},
                "changes": {"type": "array", "description": "Its changes, as `deploy` replies (API §7.2)."},
                "counts": {"type": "object", "additionalProperties": {"type": "integer", "minimum": 0, "maximum": MOST_AGREED}, "description": "Of a deployment past an event's bound, in place of `changes`: how many of its changes are of each `change`."},
                "read": next_action,
            },
            "required": ["event", "number"],
            "oneOf": [{"required": ["changes"]}, {"required": ["counts", "read"]}],
        }),
        json!({
            "description": EventName::Reloaded.description(),
            "properties": {
                "event": {"const": "reloaded"},
                "untrusted": untrusted,
                "workers": {"type": "integer", "minimum": 0, "maximum": u32::MAX, "description": "How many programs were started."},
            },
            "required": ["event", "workers"],
        }),
        json!({
            "description": EventName::Refused.description(),
            "properties": {
                "event": {"const": "refused"},
                "untrusted": untrusted,
                "error": generator.subschema_for::<LineErrorSchema>(),
                "fix": {"type": "string", "description": "What to do next, as an instruction, the same each time for a reason."},
            },
            "required": ["event", "error", "fix"],
        }),
        json!({
            "description": EventName::Worker.description(),
            "properties": {
                "event": {"const": "worker"},
                "untrusted": untrusted,
                "worker": worker,
                "status": {"type": "integer", "minimum": 0, "maximum": u32::MAX, "description": "The status that the program ended with, where it ended with one."},
            },
            "required": ["event", "worker"],
        }),
        json!({
            "description": EventName::Said.description(),
            "properties": {
                "event": {"const": "said"},
                "untrusted": untrusted,
                "worker": worker,
                "stream": {"enum": ["out", "err"], "description": "The stream that the program wrote the line on."},
                "text": {"type": "string", "description": "The line without its line feed, read as UTF-8 with U+FFFD for what is not; where `text_cut` holds, as many of its first characters as let the event fit."},
                "text_cut": {"const": true, "description": "Present where the event that held the whole line would be past the bound of an event."},
            },
            "required": ["event", "worker", "stream", "text"],
        }),
    ]
}
