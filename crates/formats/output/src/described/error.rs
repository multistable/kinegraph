// SPDX-License-Identifier: Apache-2.0
//! A reason that an invocation of a leaf can meet, as the leaf's description lists it in `errors` (command line §7). A line's known reason is one too (`LineReason::Known`), that of a line refused before any leaf ran among them.
//!
//! It is made from a reason alone, the program's own or the API's, so its name and its exit class are the reason's, and a reason that this build does not know is none of a leaf's. The rest of the reason is given where the reason is described by its name ([`ReasonSense`](crate::ReasonSense)), and by the refusal that carries it.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};

use crate::problem::REASON_PATTERN;
use crate::{Answers, Code, ProgramReason, Reason};

/// A reason that an invocation of a leaf can meet, written with its `reason` and its exit class as `exit`.
///
/// # Examples
///
/// ```
/// use kinegraph_output::{LeafError, ProgramReason};
///
/// let error = LeafError::Program(ProgramReason::NoSpace);
/// assert_eq!(serde_json::to_string(&error)?, r#"{"reason":"no_space","exit":2}"#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeafError {
    /// One of the program's own reasons (command line §5).
    Program(ProgramReason),
    /// One of the API's, which a call of the leaf's can be answered with (API §4).
    Server(Reason),
}

impl LeafError {
    /// Returns the reason that has the name, the program's own before the API's, or none where this build knows no reason of the name.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        ProgramReason::named(name)
            .map(Self::Program)
            .or_else(|| Reason::named(name).map(Self::Server))
    }

    /// Returns the reason's name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Program(reason) => reason.name(),
            Self::Server(reason) => reason.name(),
        }
    }

    /// Returns the reason's code.
    #[must_use]
    pub fn code(self) -> Code {
        match self {
            Self::Program(reason) => reason.code(),
            Self::Server(reason) => Code::from(reason.class()),
        }
    }

    /// Returns who can clear a refusal for the reason.
    #[must_use]
    pub const fn answers(self) -> Answers {
        match self {
            Self::Program(reason) => reason.answers(),
            Self::Server(reason) => reason.answers(),
        }
    }
}

impl Serialize for LeafError {
    /// Writes the parts in the order of the description's row: `reason` and `exit`.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut error = serializer.serialize_map(Some(2))?;
        error.serialize_entry("reason", self.name())?;
        error.serialize_entry("exit", &self.code().exit_class())?;
        error.end()
    }
}

impl JsonSchema for LeafError {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("LeafError")
    }

    /// States `exit` between the least and the most exit class of the seven codes, as `Code::ALL` gives them.
    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        let exits = Code::ALL.map(Code::exit_class);
        let (least, most) = (exits.iter()).fold((u8::MAX, u8::MIN), |(least, most), &exit| {
            (least.min(exit), most.max(exit))
        });
        json_schema!({
            "type": "object",
            "description": "A reason that an invocation of the leaf can meet: its name, which `describe` answers with the rest of the reason, and its exit class.",
            "properties": {
                "reason": {"type": "string", "pattern": REASON_PATTERN, "description": "The reason's fixed name."},
                "exit": {"type": "integer", "minimum": least, "maximum": most, "description": "The exit class that a refusal for the reason ends with (command line §4)."},
            },
            "required": ["reason", "exit"],
        })
    }
}
