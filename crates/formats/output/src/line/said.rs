// SPDX-License-Identifier: Apache-2.0
//! What a line says happened: a result, or a refusal with its `error` and `fix` (command line §2).
//!
//! The two are one closed sum, [`Said`], so a line holds `result` or `error` and `fix`, never both and never neither. A refusal is made from a [`ProgramRefusal`], or carries a server's problem whole (command line §5): its code is the problem's class, its message the problem's title, its details and its fix the problem's own, and who answers it is the one that the list of reasons gives its reason, or none where the reason is one that this build does not know.

use std::num::NonZeroU32;

use serde::{Serialize, Serializer};
use serde_json::{Map, Value};

use crate::line::result::LeafResult;
use crate::line::text::Unwritten;
use crate::{Answers, Code, LeafError, ProblemRead, ProgramRefusal};

/// What a line says happened.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    /// The leaf did what it was asked: `ok` is `true`.
    Result(Ran),
    /// The invocation is refused: `ok` is `false`.
    Refusal(Refused),
}

/// A result: what the leaf ran with, and what it gives.
#[derive(Clone, Debug, PartialEq)]
pub struct Ran {
    /// What the leaf ran with, by name, and an empty object where it was given nothing.
    pub args: Map<String, Value>,
    /// What the leaf gives, of the form that its description states; or, where `--out` is given, the file that holds it.
    pub result: Value,
    /// Whether the result is a part of the whole, which the next actions ask for the rest of.
    pub result_cut: bool,
    /// Whether the result holds content that a run, a delivery or an upkeep carried (command line §11).
    pub untrusted: bool,
}

impl Ran {
    /// Returns the result `result` of a leaf that ran with `args`, whole and trusted.
    ///
    /// # Errors
    ///
    /// [`Unwritten::NotJson`] where the result cannot be written as JSON.
    pub fn of<T: LeafResult>(args: Map<String, Value>, result: &T) -> Result<Self, Unwritten> {
        Self::written(args, result)
    }

    /// Returns the result of a leaf that ran with `args` and wrote its whole result to the file `out` (command line §10).
    ///
    /// # Errors
    ///
    /// [`Unwritten::NotJson`] where the file's description cannot be written as JSON.
    pub fn out(args: Map<String, Value>, out: &Out) -> Result<Self, Unwritten> {
        Self::written(args, out)
    }

    /// Returns `result`, written as JSON, of a leaf that ran with `args`.
    fn written(args: Map<String, Value>, result: &impl Serialize) -> Result<Self, Unwritten> {
        let result = serde_json::to_value(result).map_err(|_| Unwritten::NotJson)?;
        Ok(Self {
            args,
            result,
            result_cut: false,
            untrusted: false,
        })
    }
}

/// The result of a leaf that was given `--out`: the file that holds its whole result (command line §10).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Out {
    /// The file, as the system resolves it.
    pub out: String,
    /// How many bytes it holds.
    pub bytes: u64,
    /// The SHA-256 of what it holds, written as a digest is: `sha256:` and 64 lower-case hexadecimal digits.
    pub sha256: String,
}

/// A refusal: its `error`, its `fix`, and what the leaf ran with, where it read its arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    /// What the leaf ran with, where a leaf read its arguments.
    pub args: Option<Map<String, Value>>,
    /// Why.
    pub error: LineError,
    /// What to do next, as an instruction, the same each time for a reason.
    pub fix: String,
}

impl From<&ProgramRefusal> for Refused {
    /// Returns the refusal of the program's own, with its reason's code, message, fix and who answers it.
    fn from(refusal: &ProgramRefusal) -> Self {
        let reason = refusal.reason();
        Self {
            args: None,
            error: LineError {
                code: reason.code(),
                reason: LineReason::Known(LeafError::Program(reason)),
                answers: Some(reason.answers()),
                message: reason.message().to_owned(),
                details: refusal.details(),
                details_cut: false,
                attempts: None,
            },
            fix: reason.fix().to_owned(),
        }
    }
}

impl From<&ProblemRead> for Refused {
    /// Returns the refusal that carries a server's problem whole (command line §5).
    fn from(problem: &ProblemRead) -> Self {
        let reason = problem.reason().map_or_else(
            || LineReason::Later(problem.reason_name().to_owned()),
            |reason| LineReason::Known(LeafError::Server(reason)),
        );
        Self {
            args: None,
            error: LineError {
                code: Code::from(problem.class()),
                answers: reason.answers(),
                reason,
                message: problem.title().to_owned(),
                details: problem.details().clone(),
                details_cut: false,
                attempts: None,
            },
            fix: problem.fix().to_owned(),
        }
    }
}

/// The parts of a refusal's `error` (command line §2).
///
/// Its code and who answers it are its reason's where this build knows the reason, so the three are made together, by a refusal of the program's own or a server's problem, and read alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineError {
    /// One of the seven codes, which sets the exit class.
    pub(crate) code: Code,
    /// The fixed name of why.
    pub(crate) reason: LineReason,
    /// Who can clear the refusal, or none where the reason is a server's that this build does not know.
    pub(crate) answers: Option<Answers>,
    /// The reason's sentence.
    pub message: String,
    /// What this refusal says beyond its reason, under the keys that the reason states.
    pub details: Map<String, Value>,
    /// Whether a server's details were cut to the bound of a line (command line §10).
    pub details_cut: bool,
    /// How many times the session has met this reason for the same invocation, this one among them (command line §12).
    pub attempts: Option<NonZeroU32>,
}

impl LineError {
    /// Returns the code, which sets the exit class.
    #[must_use]
    pub const fn code(&self) -> Code {
        self.code
    }

    /// Returns the reason.
    #[must_use]
    pub const fn reason(&self) -> &LineReason {
        &self.reason
    }

    /// Returns who can clear the refusal, or none where the reason is a server's that this build does not know.
    #[must_use]
    pub const fn answers(&self) -> Option<Answers> {
        self.answers
    }
}

/// A refusal's reason: one that this build knows, the program's own or the API's, or a server's that it does not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LineReason {
    /// One that this build knows: the program's own (command line §5), or one of the API's, which a server's problem named (API §4).
    Known(LeafError),
    /// A name that is no reason of this build's, as it was written: a server's, which a later build wrote. The line's reader (`WireError::error`, under [`Line::read`](crate::Line::read)) and the problem's reader (the `deserialize` of [`ProblemRead`](crate::ProblemRead)) make one of a reason's name alone; [`LineReason::named`] keeps any text.
    Later(String),
}

impl LineReason {
    /// Returns the reason that has the name: one that this build knows, as [`LeafError::named`] finds it, or one that it does not.
    #[must_use]
    pub fn named(name: &str) -> Self {
        LeafError::named(name).map_or_else(|| Self::Later(name.to_owned()), Self::Known)
    }

    /// Returns the reason's name, as the line's `error` writes it.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Known(reason) => reason.name(),
            Self::Later(name) => name,
        }
    }

    /// Returns the code and who answers a refusal for the reason, or none where this build does not know the reason.
    #[must_use]
    pub fn fixed(&self) -> Option<(Code, Answers)> {
        match self {
            Self::Known(reason) => Some((reason.code(), reason.answers())),
            Self::Later(_) => None,
        }
    }

    /// Returns who can clear a refusal for the reason, or none where this build does not know the reason.
    #[must_use]
    pub const fn answers(&self) -> Option<Answers> {
        match self {
            Self::Known(reason) => Some(reason.answers()),
            Self::Later(_) => None,
        }
    }
}

impl Serialize for LineReason {
    /// Writes the reason as its name.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}
