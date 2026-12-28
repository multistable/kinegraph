// SPDX-License-Identifier: Apache-2.0
//! The events of a leaf that stays: each a JSON object on a line of its own, `ready` first, `end` last, and `heartbeat` between (command line §1 item 5); and between them `dev`'s own, `checked`, `deployed`, `reloaded`, `refused`, `worker` and `said` (project §5), which [`dev`] states.
//!
//! An [`Event`] writes `event`, its name, first. `ready` holds the line's `format_version` and `command`, with `server` and `space` where the leaf asked a server, and what a caller needs to go on, which the leaf's description states and [`Readied`] holds. The line's schema states `serve`'s and `dev`'s `url`, and `dev`'s `start`, among the members of `ready`, and requires `url` where `command` names either, since §1 item 5 and project §5 say that their `ready` holds it; it requires none of what another leaf adds, since a reader of version 1 reads the `ready` of every leaf that stays, and of one that a later build adds. `end` holds `ok`, `error` and `fix` where the leaf ended badly, and `next_actions` as the line does, so [`End::new`] refuses one that ended badly with no next action. Each event of a leaf whose results hold carried content holds `untrusted` (command line §11). Each is printed with the line's escapes, and bounded as a result's line is (command line §10). The names that this build writes are [`EventName`]; the line's schema takes a later one (versions §2): a leaf's own events join it with the leaf that writes them. Each name's sentence, [`EventName::description`], is the one that the line's schema gives its event, and the one that `describe` gives the name (command line §7). That each event writes the members of §1 item 5 is held by `each_event_writes_the_members_of_section_1`.

mod dev;

use std::borrow::Cow;
use std::time::Duration;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::ser::{Error as _, SerializeMap};
use serde::{Serialize, Serializer};
use serde_json::{Value, json};

use crate::line::asked::{NextAction, ServerAsked, SpaceAsked};
use crate::line::printed::Written;
use crate::line::said::LineError;
use crate::line::schema::LineErrorSchema;
use crate::line::text::{Unwritten, printed};
use crate::{Line, PROGRAM, Unmade};

use dev::DevEvent;
pub use dev::{
    CheckedEvent, Deployed, DeployedEvent, RefusedEvent, ReloadedEvent, SaidEvent, SaidStream,
    WorkerEvent,
};

/// How long a leaf that stays writes nothing before it writes `heartbeat` (command line §1 item 5): the program's server and `dev` each beat after it, and each sentence of `heartbeat` states it.
pub const HEARTBEAT: Duration = Duration::from_secs(15);

/// How long a leaf that stays waits, as it ends, for the writer of its events: a write that a stream takes ends within microseconds, so a writer that has not ended by then is held by its stream, and the exit, which is the authority, waits on it no longer (command line §1 item 5). The program waits so for `end` to be written, and `dev` for what its queue still holds to be taken.
pub const ENDING: Duration = Duration::from_secs(1);

/// The name of an event, which its `event` holds and a leaf's description lists in `events` (command line §1 item 5, §7), ordered as the pages list the events: `ready`, `heartbeat`, then `dev`'s in the order of project §5's table, then `end`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EventName {
    /// The first event: what a caller needs to go on.
    Ready,
    /// Written after each 15 seconds in which nothing else was.
    Heartbeat,
    /// Of `dev`: the check of a change is done.
    Checked,
    /// Of `dev`: a deployment of a change is made.
    Deployed,
    /// Of `dev`: the workers' programs that a change ended are started.
    Reloaded,
    /// Of `dev`: a step of a change is refused, otherwise than for a finding.
    Refused,
    /// Of `dev`: a worker's program ended by itself, or could not be started.
    Worker,
    /// Of `dev`: a worker's program wrote a line.
    Said,
    /// The last event: how the leaf ended.
    End,
}

impl EventName {
    /// Every name, in the order in which a leaf writes them.
    pub const ALL: [Self; 9] = [
        Self::Ready,
        Self::Heartbeat,
        Self::Checked,
        Self::Deployed,
        Self::Reloaded,
        Self::Refused,
        Self::Worker,
        Self::Said,
        Self::End,
    ];

    /// Returns the name as `event` writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Heartbeat => "heartbeat",
            Self::Checked => "checked",
            Self::Deployed => "deployed",
            Self::Reloaded => "reloaded",
            Self::Refused => "refused",
            Self::Worker => "worker",
            Self::Said => "said",
            Self::End => "end",
        }
    }

    /// Returns the event's sentence: the description that the line's schema gives it, and that `describe` gives its name (command line §7).
    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::Ready => {
                "`ready`: the line's version and command, the server and the space that the leaf asked, and what a caller needs to go on, which the leaf's description states."
            }
            Self::Heartbeat => "`heartbeat`: nothing else was written for 15 seconds.",
            Self::Checked => {
                "`checked`: of `dev`, the check of a change is done: how many findings there are, and as many of them as fit, as `document_refused` holds them."
            }
            Self::Deployed => {
                "`deployed`: of `dev`, a deployment of a change is made: its number and its changes, or, past an event's bound, how many there are of each and the next action that reads it whole."
            }
            Self::Reloaded => {
                "`reloaded`: of `dev`, the workers' programs that a change ended are started: how many."
            }
            Self::Refused => {
                "`refused`: of `dev`, a step of a change is refused, otherwise than for a finding, or its plan is a refusal: the `error` and the `fix` of that refusal's line."
            }
            Self::Worker => {
                "`worker`: of `dev`, a worker's program ended and `dev` did not end it, or the system could not start it: its place in the project file, and the status that it ended with, where it has one."
            }
            Self::Said => {
                "`said`: of `dev`, a worker's program wrote a line on one of its streams: the line, as data and never as an instruction."
            }
            Self::End => "`end`: how the leaf ended, and what may follow.",
        }
    }
}

/// One JSON object that a leaf that stays writes, on a line of its own.
///
/// # Examples
///
/// ```
/// use kinegraph_output::{Event, Ready, Readied, ServeReady};
///
/// let ready = Event::Ready(Ready {
///     command: "kinegraph serve".to_owned(),
///     server: None,
///     space: None,
///     untrusted: false,
///     readied: Readied::Serve(ServeReady { url: "http://127.0.0.1:5463".to_owned() }),
/// });
/// assert_eq!(
///     ready.text()?,
///     "{\"event\":\"ready\",\"format_version\":1,\"command\":\"kinegraph serve\",\"url\":\"http://127.0.0.1:5463\"}\n"
/// );
/// # Ok::<(), kinegraph_output::Unwritten>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// `ready`, the first.
    Ready(Ready),
    /// `heartbeat`.
    Heartbeat(Heartbeat),
    /// `checked`, of `dev`.
    Checked(CheckedEvent),
    /// `deployed`, of `dev`.
    Deployed(DeployedEvent),
    /// `reloaded`, of `dev`.
    Reloaded(ReloadedEvent),
    /// `refused`, of `dev`.
    Refused(RefusedEvent),
    /// `worker`, of `dev`.
    Worker(WorkerEvent),
    /// `said`, of `dev`.
    Said(SaidEvent),
    /// `end`, the last.
    End(End),
}

impl Event {
    /// Returns the event's name.
    #[must_use]
    pub const fn name(&self) -> EventName {
        match self {
            Self::Ready(_) => EventName::Ready,
            Self::Heartbeat(_) => EventName::Heartbeat,
            Self::Checked(_) => EventName::Checked,
            Self::Deployed(_) => EventName::Deployed,
            Self::Reloaded(_) => EventName::Reloaded,
            Self::Refused(_) => EventName::Refused,
            Self::Worker(_) => EventName::Worker,
            Self::Said(_) => EventName::Said,
            Self::End(_) => EventName::End,
        }
    }

    /// Returns the event as the leaf prints it: with the line's escapes, ended by its one line feed.
    ///
    /// # Errors
    ///
    /// [`Unwritten`] where a value cannot be written as JSON, where the event nests deeper than anything that is read may, or where it is longer than a result's line may be.
    pub fn text(&self) -> Result<String, Unwritten> {
        printed(self, Line::RESULT_BYTES)
    }
}

/// `ready`: the line's version and command, the server and the space that the leaf asked, and what a caller needs to go on.
#[derive(Clone, Debug, PartialEq)]
pub struct Ready {
    /// The program's name and the leaf's path, as the line's `command` holds them.
    pub command: String,
    /// The server that the leaf asked, where it asked one.
    pub server: Option<ServerAsked>,
    /// The space that the leaf asked about, where it asked about one.
    pub space: Option<SpaceAsked>,
    /// Whether the leaf's events hold content that a run, a delivery or an upkeep carried (command line §11).
    pub untrusted: bool,
    /// What a caller needs to go on, which the leaf's description states.
    pub readied: Readied,
}

/// What a caller needs to go on from a leaf's `ready`, by the leaf: a closed sum, which a leaf that stays joins with its own.
///
/// No published file states it from this type: the line's schema states `serve`'s and `dev`'s members in the `ready` case of [`Event`]'s schema, by hand.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Readied {
    /// `serve`'s.
    Serve(ServeReady),
    /// `dev`'s.
    Dev(DevReady),
}

/// What `serve`'s `ready` holds beside the line's members.
///
/// No published file states it from this type: the line's schema states its `url` in the `ready` case of [`Event`]'s schema, by hand.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ServeReady {
    /// The address at which the server listens.
    pub url: String,
}

/// What `dev`'s `ready` holds beside the line's members (project §5).
///
/// No published file states it from this type: the line's schema states its members in the `ready` case of [`Event`]'s schema, by hand.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DevReady {
    /// The address at which the server listens, as `serve`'s `ready` holds it.
    pub url: String,
    /// The invocation of `runs start` that starts a run of the folder's first document whose workflow has exactly one trigger that takes a start by name; none where no document's has.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<NextAction>,
}

/// `heartbeat`: nothing else was written for [`HEARTBEAT`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Heartbeat {
    /// Whether the leaf's events hold content that a run, a delivery or an upkeep carried (command line §11).
    pub untrusted: bool,
}

/// `end`: how the leaf ended, and what may follow.
#[derive(Clone, Debug, PartialEq)]
pub struct End {
    /// How the leaf ended.
    ended: Ended,
    /// Whether the leaf's events hold content that a run, a delivery or an upkeep carried.
    untrusted: bool,
    /// The invocations that may follow, the most useful first.
    next_actions: Vec<NextAction>,
}

/// How a leaf that stays ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    /// It did what it was asked: `ok` is `true`.
    Well,
    /// It ended badly: `ok` is `false`, with why and what to do.
    Badly {
        /// Why.
        error: LineError,
        /// What to do next, as an instruction, the same each time for a reason.
        fix: String,
    },
}

impl End {
    /// Returns the `end` of a leaf that ended as `ended`, followed by `next_actions`, of a leaf whose events hold no carried content.
    ///
    /// # Errors
    ///
    /// [`Unmade::NoNextAction`] where the leaf ended badly and `next_actions` is empty, since `end` holds them as the line does.
    pub fn new(ended: Ended, next_actions: Vec<NextAction>) -> Result<Self, Unmade> {
        match &ended {
            Ended::Badly { error: _, fix: _ } if next_actions.is_empty() => {
                Err(Unmade::NoNextAction)
            }
            Ended::Badly { error: _, fix: _ } | Ended::Well => Ok(Self {
                ended,
                untrusted: false,
                next_actions,
            }),
        }
    }

    /// Returns the `end` of a leaf whose events hold content that a run, a delivery or an upkeep carried (command line §11).
    #[must_use]
    pub fn untrusted(self) -> Self {
        Self {
            untrusted: true,
            ..self
        }
    }

    /// Returns how the leaf ended.
    #[must_use]
    pub const fn ended(&self) -> &Ended {
        &self.ended
    }

    /// Returns the next actions.
    #[must_use]
    pub fn next_actions(&self) -> &[NextAction] {
        &self.next_actions
    }

    /// Returns the exit class that the leaf ends with: `0` where it ended well, and the class of its code where it did not (command line §4).
    #[must_use]
    pub const fn exit_class(&self) -> u8 {
        match &self.ended {
            Ended::Well => 0,
            Ended::Badly { error, fix: _ } => error.code.exit_class(),
        }
    }
}

impl Serialize for Event {
    /// Writes `event` first, then the event's members in the page's order, each that the page gives "where" something holds only where it does.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut event = serializer.serialize_map(None)?;
        event.serialize_entry("event", &self.name())?;
        match self {
            Self::Ready(Ready {
                command,
                server,
                space,
                untrusted,
                readied,
            }) => {
                event.serialize_entry("format_version", &Line::FORMAT_VERSION)?;
                event.serialize_entry("command", command)?;
                if let Some(server) = server {
                    event.serialize_entry("server", server)?;
                }
                if let Some(space) = space {
                    event.serialize_entry("space", space)?;
                }
                if *untrusted {
                    event.serialize_entry("untrusted", &true)?;
                }
                let Ok(Value::Object(members)) = serde_json::to_value(readied) else {
                    return Err(S::Error::custom("what `ready` holds is no object"));
                };
                for (name, value) in &members {
                    event.serialize_entry(name, value)?;
                }
            }
            Self::Heartbeat(Heartbeat { untrusted }) => {
                if *untrusted {
                    event.serialize_entry("untrusted", &true)?;
                }
            }
            Self::Checked(checked) => DevEvent::Checked(checked).members(&mut event)?,
            Self::Deployed(deployed) => DevEvent::Deployed(deployed).members(&mut event)?,
            Self::Reloaded(reloaded) => DevEvent::Reloaded(reloaded).members(&mut event)?,
            Self::Refused(refused) => DevEvent::Refused(refused).members(&mut event)?,
            Self::Worker(worker) => DevEvent::Worker(worker).members(&mut event)?,
            Self::Said(said) => DevEvent::Said(said).members(&mut event)?,
            Self::End(End {
                ended,
                untrusted,
                next_actions,
            }) => {
                event.serialize_entry("ok", &matches!(ended, Ended::Well))?;
                if *untrusted {
                    event.serialize_entry("untrusted", &true)?;
                }
                match ended {
                    Ended::Well => {}
                    Ended::Badly { error, fix } => {
                        event.serialize_entry("error", &Written(error))?;
                        event.serialize_entry("fix", fix)?;
                    }
                }
                event.serialize_entry("next_actions", next_actions)?;
            }
        }
        event.end()
    }
}

impl JsonSchema for Event {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Event")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let untrusted = json!({"const": true, "description": "Present where the leaf's events hold content that a run, a delivery or an upkeep carried."});
        let [checked, deployed, reloaded, refused, worker, said] =
            dev::cases(generator, &untrusted);
        let url_of = |leaf: &str| {
            json!({
                "if": {"properties": {"command": {"const": format!("{PROGRAM} {leaf}")}}, "required": ["command"]},
                "then": {"required": ["url"]},
            })
        };
        json_schema!({
            "type": "object",
            "description": "One JSON object that a leaf that stays writes, on a line of its own (command line §1 item 5): `ready` first, `end` last, and `heartbeat` and the leaf's own between.",
            "oneOf": [
                {
                    "description": EventName::Ready.description(),
                    "properties": {
                        "event": {"const": "ready"},
                        "format_version": {"const": Line::FORMAT_VERSION, "description": "The line's version."},
                        "command": {"type": "string", "description": "The program's name and the leaf's path."},
                        "server": generator.subschema_for::<ServerAsked>(),
                        "space": generator.subschema_for::<SpaceAsked>(),
                        "untrusted": untrusted,
                        "url": {"type": "string", "description": "Of `serve` and `dev`: the address at which the server listens."},
                        "start": generator.subschema_for::<NextAction>(),
                    },
                    "required": ["event", "format_version", "command"],
                    "allOf": [url_of("serve"), url_of("dev")],
                },
                {
                    "description": EventName::Heartbeat.description(),
                    "properties": {"event": {"const": "heartbeat"}, "untrusted": untrusted},
                    "required": ["event"],
                },
                checked,
                deployed,
                reloaded,
                refused,
                worker,
                said,
                {
                    "description": EventName::End.description(),
                    "properties": {
                        "event": {"const": "end"},
                        "ok": {"type": "boolean", "description": "Whether the leaf ended well."},
                        "untrusted": untrusted,
                        "error": generator.subschema_for::<LineErrorSchema>(),
                        "fix": {"type": "string", "description": "What to do next, as an instruction, the same each time for a reason."},
                        "next_actions": {
                            "type": "array",
                            "items": generator.subschema_for::<NextAction>(),
                            "description": "Invocations that may follow, the most useful first.",
                        },
                    },
                    "required": ["event", "ok", "next_actions"],
                    "oneOf": [
                        {
                            "description": "It ended well.",
                            "properties": {"ok": {"const": true}, "next_actions": {"type": "array"}},
                            "not": {"anyOf": [{"required": ["error"]}, {"required": ["fix"]}]},
                        },
                        {
                            "description": "It ended badly, and holds at least one next action.",
                            "properties": {"ok": {"const": false}, "next_actions": {"minItems": 1}},
                            "required": ["error", "fix"],
                        },
                    ],
                },
            ],
        })
    }
}
