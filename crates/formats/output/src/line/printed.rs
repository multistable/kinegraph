// SPDX-License-Identifier: Apache-2.0
//! The line: the one JSON object that the program prints for an invocation that asks for it (command line §1, §2).
//!
//! A [`Line`] holds what it says as one closed sum, so it holds `result` or `error` and `fix` and never both, and it is made by [`Line::new`], which refuses a refusal with no next action, since a refusal's list holds at least the invocation that describes the leaf that refused (command line §2), or by [`Line::of_result`], of a result, which needs none. It writes its fields in the page's order, `format_version` first, and a field that the page gives "where" something holds only where it does: `result_cut`, `untrusted` and `details_cut` where they are `true`. That it writes the fields of §2 is held by `the_line_writes_the_fields_of_section_2`.

use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};

use crate::line::asked::{NextAction, ServerAsked, SpaceAsked};
use crate::line::said::{LineError, Ran, Said};

/// The one JSON object that the program prints for an invocation.
///
/// # Examples
///
/// ```
/// use kinegraph_output::{Line, NextAction, Said, ProgramRefusal, Refused, UnknownLeaf};
///
/// let refusal = ProgramRefusal::UnknownLeaf(UnknownLeaf { words: "chek".to_owned() });
/// let describe = NextAction {
///     command: "kinegraph describe".to_owned(),
///     description: "Describe the program: its version, and every leaf of its tree.".to_owned(),
/// };
/// let line = Line::new(
///     "kinegraph chek".to_owned(),
///     Said::Refusal(Refused::from(&refusal)),
///     vec![describe],
/// )?;
/// assert_eq!(line.exit_class(), 2);
/// let text = line.text()?;
/// assert!(text.starts_with(r#"{"format_version":1,"ok":false,"command":"kinegraph chek","error":{"code":"usage","reason":"unknown_leaf","answers":"caller","#));
/// assert_eq!(Line::read(&text)?, line);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// The program's name and the path of the leaf that answered, or the words that were read as a path.
    command: String,
    /// What happened.
    said: Said,
    /// The server that the leaf asked, where it asked one.
    server: Option<ServerAsked>,
    /// The space that the leaf asked about, where it asked about one.
    space: Option<SpaceAsked>,
    /// The invocations that may follow, the most useful first.
    next_actions: Vec<NextAction>,
}

/// Why a line is not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unmade {
    /// A refusal is given no next action: its list holds at least the invocation that describes the leaf that refused (command line §2).
    NoNextAction,
}

impl std::fmt::Display for Unmade {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoNextAction => formatter.write_str("a refusal holds at least one next action"),
        }
    }
}

impl std::error::Error for Unmade {}

impl Line {
    /// The line's version (command line §3).
    pub const FORMAT_VERSION: u64 = 1;

    /// Returns the line of `command`, which says `said`, followed by `next_actions`, with no server and no space.
    ///
    /// # Errors
    ///
    /// [`Unmade::NoNextAction`] where it says a refusal and `next_actions` is empty.
    pub fn new(command: String, said: Said, next_actions: Vec<NextAction>) -> Result<Self, Unmade> {
        match said {
            Said::Refusal(_) if next_actions.is_empty() => Err(Unmade::NoNextAction),
            Said::Refusal(_) => Ok(Self {
                command,
                said,
                server: None,
                space: None,
                next_actions,
            }),
            Said::Result(ran) => Ok(Self::of_result(command, ran, next_actions)),
        }
    }

    /// Returns the line of `command`, which says the result `ran`, followed by `next_actions`, with no server and no space; it stands beside [`Line::new`] since a result's line cannot fail to be made, whatever its next actions.
    #[must_use]
    pub const fn of_result(command: String, ran: Ran, next_actions: Vec<NextAction>) -> Self {
        Self {
            command,
            said: Said::Result(ran),
            server: None,
            space: None,
            next_actions,
        }
    }

    /// Returns the line with the server that the leaf asked.
    #[must_use]
    pub fn with_server(self, server: ServerAsked) -> Self {
        Self {
            server: Some(server),
            ..self
        }
    }

    /// Returns the line with the space that the leaf asked about.
    #[must_use]
    pub fn with_space(self, space: SpaceAsked) -> Self {
        Self {
            space: Some(space),
            ..self
        }
    }

    /// Returns `command`.
    #[must_use]
    pub fn command(&self) -> &str {
        &self.command
    }

    /// Returns what the line says: a result or a refusal.
    #[must_use]
    pub const fn said(&self) -> &Said {
        &self.said
    }

    /// Returns the server that the leaf asked, where it asked one.
    #[must_use]
    pub const fn server(&self) -> Option<&ServerAsked> {
        self.server.as_ref()
    }

    /// Returns the space that the leaf asked about, where it asked about one.
    #[must_use]
    pub const fn space(&self) -> Option<&SpaceAsked> {
        self.space.as_ref()
    }

    /// Returns the next actions.
    #[must_use]
    pub fn next_actions(&self) -> &[NextAction] {
        &self.next_actions
    }

    /// Returns whether the line is a result.
    #[must_use]
    pub const fn ok(&self) -> bool {
        match self.said {
            Said::Result(_) => true,
            Said::Refusal(_) => false,
        }
    }

    /// Returns the exit class that the program ends with for the line: `0` for a result, and the class of a refusal's code (command line §4).
    #[must_use]
    pub const fn exit_class(&self) -> u8 {
        match &self.said {
            Said::Result(_) => 0,
            Said::Refusal(refused) => refused.error.code.exit_class(),
        }
    }

    /// Returns the bound of the line: a refusal's or a result's (command line §10).
    #[must_use]
    pub const fn bound(&self) -> usize {
        match self.said {
            Said::Result(_) => Self::RESULT_BYTES,
            Said::Refusal(_) => Self::REFUSAL_BYTES,
        }
    }
}

impl Serialize for Line {
    /// Writes the fields in the page's order.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut line = serializer.serialize_map(None)?;
        line.serialize_entry("format_version", &Self::FORMAT_VERSION)?;
        line.serialize_entry("ok", &self.ok())?;
        line.serialize_entry("command", &self.command)?;
        match &self.said {
            Said::Result(ran) => {
                line.serialize_entry("args", &ran.args)?;
                line.serialize_entry("result", &ran.result)?;
                if ran.result_cut {
                    line.serialize_entry("result_cut", &true)?;
                }
                if ran.untrusted {
                    line.serialize_entry("untrusted", &true)?;
                }
            }
            Said::Refusal(refused) => {
                if let Some(args) = &refused.args {
                    line.serialize_entry("args", args)?;
                }
                line.serialize_entry("error", &Written(&refused.error))?;
                line.serialize_entry("fix", &refused.fix)?;
            }
        }
        if let Some(server) = &self.server {
            line.serialize_entry("server", server)?;
        }
        if let Some(space) = &self.space {
            line.serialize_entry("space", space)?;
        }
        line.serialize_entry("next_actions", &self.next_actions)?;
        line.end()
    }
}

/// A refusal's `error`, as the line writes it: its parts in the page's order, each that the page gives "where" something holds only where it does.
pub(crate) struct Written<'a>(pub(crate) &'a LineError);

impl Serialize for Written<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let LineError {
            code,
            reason,
            answers,
            message,
            details,
            details_cut,
            attempts,
        } = self.0;
        let mut error = serializer.serialize_map(None)?;
        error.serialize_entry("code", code)?;
        error.serialize_entry("reason", reason)?;
        if let Some(answers) = answers {
            error.serialize_entry("answers", answers)?;
        }
        error.serialize_entry("message", message)?;
        error.serialize_entry("details", details)?;
        if *details_cut {
            error.serialize_entry("details_cut", &true)?;
        }
        if let Some(attempts) = attempts {
            error.serialize_entry("attempts", attempts)?;
        }
        error.end()
    }
}
