// SPDX-License-Identifier: Apache-2.0
//! An expression: a text that `JSONata` reads, parsed once and held to its bounds.

use jsonata_core::ast::AstNode;
use jsonata_core::evaluator::error_code_prefix;
use jsonata_core::parser::{self, ParserError};

use crate::bounds::{MOST_CHARACTERS, MOST_DEPTH, depth};
use crate::failure::{Refusal, Unread};
use crate::refused::refused;

/// An expression in `JSONata`, within its bounds.
#[derive(Debug, Clone)]
pub struct Expression {
    /// The tree that the parse gave, which is the one evaluated.
    tree: AstNode,
}

impl Expression {
    /// Parses `text`, and refuses it where it holds more than [`MOST_CHARACTERS`] code
    /// points, where `JSONata` reads no expression in it, where its tree is deeper than
    /// [`MOST_DEPTH`], or where it writes what it may not.
    ///
    /// # Errors
    ///
    /// Returns the [`Refusal`] of the first of those that it finds, in that order.
    pub fn parse(text: &str) -> Result<Self, Refusal> {
        let characters = text.chars().count();
        if characters > MOST_CHARACTERS {
            return Err(Refusal::Long { characters });
        }
        let tree = parser::parse(text).map_err(|error| unread(text, &error))?;
        if depth(&tree, MOST_DEPTH) > MOST_DEPTH {
            return Err(Refusal::Deep);
        }
        if let Some(refusal) = refused(&tree) {
            return Err(refusal);
        }
        Ok(Self { tree })
    }

    /// Returns the tree that the parse gave.
    pub(crate) fn tree(&self) -> &AstNode {
        &self.tree
    }
}

/// Returns the refusal of `text`, in which the parser found `error`. What `JSONata` says
/// opens with its code where it gives one, and the parser puts words of its own in front
/// of what it says of a syntax, which are left out. The parser reads no text nested more
/// than 1,000 levels, as it counts them, and says so with the code `U1002`: such a text is
/// unread, whatever its depth by [`MOST_DEPTH`]'s count.
fn unread(text: &str, error: &ParserError) -> Refusal {
    let message = match error {
        ParserError::InvalidSyntax(said) => said.clone(),
        ParserError::UnexpectedToken(_)
        | ParserError::UnexpectedEnd
        | ParserError::InvalidNumber(_)
        | ParserError::UnclosedString
        | ParserError::InvalidEscape(_)
        | ParserError::UnclosedComment
        | ParserError::UnclosedBacktick
        | ParserError::Expected {
            expected: _,
            found: _,
        }
        | ParserError::Coded {
            code: _,
            message: _,
        } => error.to_string(),
    };
    let code = error_code_prefix(&message).map(str::to_owned);
    let at = parser::trace(text).error_span.map(|(from, to)| from..to);
    Refusal::Unread(Unread { code, message, at })
}
