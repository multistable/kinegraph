// SPDX-License-Identifier: Apache-2.0
//! The events of a leaf that stays: each a JSON object on a line of its own, `ready` first, `end` last, and `heartbeat` between (command line §1 item 5).
//!
//! An [`Event`] writes `event`, its name, first. `ready` holds the line's `format_version` and `command`, with `server` and `space` where the leaf asked a server, and what a caller needs to go on, which the leaf's description states and [`Readied`] holds. The line's schema states `serve`'s `url` among the members of `ready`, and requires it where `command` names `serve`, since §1 item 5 says that `serve`'s holds it; it requires none of what another leaf adds, since a reader of version 1 reads the `ready` of every leaf that stays, and of one that a later build adds. `end` holds `ok`, `error` and `fix` where the leaf ended badly, and `next_actions` as the line does, so [`End::new`] refuses one that ended badly with no next action. Each event of a leaf whose results hold carried content holds `untrusted` (command line §11). Each is printed with the line's escapes, and bounded as a result's line is (command line §10). The names that this build writes are [`EventName`]; the line's schema takes a later one (versions §2): a leaf's own events join it with the leaf that writes them. Each name's sentence, [`EventName::description`], is the one that the line's schema gives its event, and the one that `describe` gives the name (command line §7). That each event writes the members of §1 item 5 is held by `each_event_writes_the_members_of_section_1`.

use std::borrow::Cow;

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

/// The name of an event, which its `event` holds and a leaf's description lists in `events` (command line §1 item 5, §7), ordered as the page lists the events: `ready`, `heartbeat`, `end`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EventName {
    /// The first event: what a caller needs to go on.
    Ready,
    /// Written after each 15 seconds in which nothing else was.
    Heartbeat,
    /// The last event: how the leaf ended.
    End,
}

impl EventName {
    /// Every name, in the order in which a leaf writes them.
    pub const ALL: [Self; 3] = [Self::Ready, Self::Heartbeat, Self::End];

    /// Returns the name as `event` writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Heartbeat => "heartbeat",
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
/// No published file states it from this type: the line's schema states `serve`'s `url` in the `ready` case of [`Event`]'s schema, by hand.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Readied {
    /// `serve`'s.
    Serve(ServeReady),
}

/// What `serve`'s `ready` holds beside the line's members.
///
/// No published file states it from this type: the line's schema states its `url` in the `ready` case of [`Event`]'s schema, by hand.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ServeReady {
    /// The address at which the server listens.
    pub url: String,
}

/// `heartbeat`: nothing else was written for 15 seconds.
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
        json_schema!({
            "type": "object",
            "description": "One JSON object that a leaf that stays writes, on a line of its own (command line §1 item 5): `ready` first, `end` last, and `heartbeat` between.",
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
                        "url": {"type": "string", "description": "Of `serve`: the address at which it listens."},
                    },
                    "required": ["event", "format_version", "command"],
                    "if": {"properties": {"command": {"const": format!("{PROGRAM} serve")}}, "required": ["command"]},
                    "then": {"required": ["url"]},
                },
                {
                    "description": EventName::Heartbeat.description(),
                    "properties": {"event": {"const": "heartbeat"}, "untrusted": untrusted},
                    "required": ["event"],
                },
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
