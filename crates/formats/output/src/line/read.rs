// SPDX-License-Identifier: Apache-2.0
//! A line as a reader takes it: its version first, and of a version that it does not know nothing else; a field that it does not know read past (command line §3).
//!
//! The version is read stricter than any other whole number of a line, in its plain spelling alone, "a whole number in its plain spelling, with no sign, fraction or exponent" (command line §3, item 1), so a line of `1.0` is of a version that it does not know. An error's `attempts` is read as the whole number where it is written with a zero fraction (types §2.6).
//!
//! The nesting is counted first, outside texts, so that a line is never read deeper than its bound (bounds §1), and it is then read with the JSON reader's own bound switched off, which is lower. A reason that this build does not know is kept by its name (command line §3, item 4). A line that is not of the form of §2 is refused: a result with an `error` or a `fix`, a refusal with a `result` or no next action, a code that is none of its set. A place of `server` or of `space` that this build does not know is read and kept by its word.

use std::num::NonZeroU32;

use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

use crate::line::asked::{NextAction, ServerAsked, SpaceAsked};
use crate::line::said::{LineError, LineReason, Ran, Refused, Said};
use crate::{Answers, Code, Line};

/// Why a text is not read as a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotALine {
    /// It is not one JSON object, or it nests deeper than anything that is read may.
    NotJson,
    /// Its `format_version` is missing, or is not one that this build knows: no other field of it is read.
    OtherVersion,
    /// It is a line of this version, and not of the form of command line §2.
    Malformed,
}

impl std::fmt::Display for NotALine {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::NotJson => "the text is not one JSON object that nests within its bound",
            Self::OtherVersion => "the line's version is not one that this build knows",
            Self::Malformed => "the line is not of the form of its version",
        })
    }
}

impl std::error::Error for NotALine {}

impl Line {
    /// Returns the line that `text` holds.
    ///
    /// # Errors
    ///
    /// [`NotALine`] where the text is not one JSON object, is of a version that this build does not know, or is not of the form of that version.
    pub fn read(text: &str) -> Result<Self, NotALine> {
        if nesting::past(text.as_bytes(), nesting::DEEPEST).is_some() {
            return Err(NotALine::NotJson);
        }
        let mut reader = serde_json::Deserializer::from_str(text);
        reader.disable_recursion_limit();
        let value = Value::deserialize(&mut reader)
            .and_then(|value| reader.end().map(|()| value))
            .map_err(|_| NotALine::NotJson)?;
        let Value::Object(object) = value else {
            return Err(NotALine::NotJson);
        };
        let version = object.get("format_version").and_then(Value::as_u64);
        if version != Some(Self::FORMAT_VERSION) {
            return Err(NotALine::OtherVersion);
        }
        let wire: Wire =
            serde_json::from_value(Value::Object(object)).map_err(|_| NotALine::Malformed)?;
        wire.line().ok_or(NotALine::Malformed)
    }
}

/// The fields of a line of version 1, as they are read, before its form is judged.
#[derive(Deserialize)]
struct Wire {
    ok: bool,
    command: String,
    args: Option<Map<String, Value>>,
    #[serde(default, deserialize_with = "present")]
    result: Option<Value>,
    result_cut: Option<bool>,
    untrusted: Option<bool>,
    error: Option<WireError>,
    fix: Option<String>,
    server: Option<ServerAsked>,
    space: Option<SpaceAsked>,
    next_actions: Vec<NextAction>,
}

/// The parts of a refusal's `error`, as they are read.
#[derive(Deserialize)]
struct WireError {
    code: Code,
    reason: String,
    answers: Option<Answers>,
    message: String,
    details: Map<String, Value>,
    details_cut: Option<bool>,
    #[serde(default, deserialize_with = "number::read_whole")]
    attempts: Option<NonZeroU32>,
}

/// Reads a field that is there as some value, `null` among them, so that a result of `null` is told from none.
fn present<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(deserializer).map(Some)
}

impl Wire {
    /// Returns the line, or none where its fields are not of the form of command line §2.
    fn line(self) -> Option<Line> {
        let Self {
            ok,
            command,
            args,
            result,
            result_cut,
            untrusted,
            error,
            fix,
            server,
            space,
            next_actions,
        } = self;
        let said = match (ok, result, error, fix) {
            (true, Some(result), None, None) => Said::Result(Ran {
                args: args?,
                result,
                result_cut: result_cut.unwrap_or(false),
                untrusted: untrusted.unwrap_or(false),
            }),
            (false, None, Some(error), Some(fix)) => Said::Refusal(Refused {
                args,
                error: error.error()?,
                fix,
            }),
            (true | false, _, _, _) => return None,
        };
        let line = Line::new(command, said, next_actions).ok()?;
        let line = match server {
            Some(server) => line.with_server(server),
            None => line,
        };
        Some(match space {
            Some(space) => line.with_space(space),
            None => line,
        })
    }
}

impl WireError {
    /// Returns the `error` that was read, or none where its reason is one that this build knows and its code or who answers it is not the reason's.
    fn error(self) -> Option<LineError> {
        let Self {
            code,
            reason,
            answers,
            message,
            details,
            details_cut,
            attempts,
        } = self;
        let reason = LineReason::named(&reason);
        match reason.fixed() {
            Some((fixed, answered)) if fixed != code || Some(answered) != answers => return None,
            Some(_) | None => {}
        }
        Some(LineError {
            code,
            reason,
            answers,
            message,
            details,
            details_cut: details_cut.unwrap_or(false),
            attempts,
        })
    }
}
