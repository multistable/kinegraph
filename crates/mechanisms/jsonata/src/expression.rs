// SPDX-License-Identifier: Apache-2.0
//! An expression: a text that `JSONata` reads, parsed once and held to its bounds.

use jsonata_core::ast::AstNode;
use jsonata_core::evaluator::error_code_prefix;
use jsonata_core::parser::{self, ParserError};
use serde_json::Value;

use crate::bounds::{Bounds, depth};
use crate::context::{Call, Places, Whole};
use crate::failure::{Failure, Refusal, Unread};
use crate::gives::{Gives, gives};
use crate::read::Read;
use crate::refused::{binds_no_name, bound_and_dropped, ranges_out_of_a_list, refused};
use crate::value;

/// An expression in `JSONata`, within its bounds.
#[derive(Debug, Clone)]
pub struct Expression {
    /// The tree that the parse gave, which is the one evaluated.
    tree: AstNode,
    /// What the tree gives.
    gives: Gives,
}

impl Expression {
    /// Parses `text`, and refuses it where it holds more code points than `bounds` allow;
    /// where `JSONata` reads no expression in it, a `:=` whose left side is no `$name` among
    /// them, which `jsonata-core`'s parser reads and `JSONata`'s refuses with `S0212`, and so
    /// with `$$` and a name with `[]` on the left, which `JSONata` reads and `jsonata-core`
    /// cannot bind, and a `..` that is no item of a list, which `JSONata`'s array constructor
    /// alone reads, and one that the two group otherwise, beside a `:=`, a condition's `?` or
    /// `:`, `??` or `?:`; where
    /// its tree is deeper than `bounds` allow; or where it writes what it may not: a
    /// function, a call of one in part, the name of a function that it may not name, or `??`
    /// or `?:`.
    ///
    /// # Errors
    ///
    /// Returns the [`Refusal`] of the first of those that it finds, in that order; of what
    /// the text may not write, the first that the walk meets: depth first and from left to
    /// right, each tree before the trees that it holds, and a path's names, bound by `@`
    /// and `#`, before its steps; then a name that the first of two binds of one step binds,
    /// which the tree no longer holds.
    pub fn parse(text: &str, bounds: Bounds) -> Result<Self, Refusal> {
        let characters = text.chars().count();
        if characters > bounds.characters {
            return Err(Refusal::Long { characters });
        }
        let tree = parser::parse(text).map_err(|error| unread(text, &error))?;
        if let Some(refusal) = binds_no_name(&tree).or_else(|| ranges_out_of_a_list(&tree)) {
            return Err(refusal);
        }
        if depth(&tree, bounds.depth) > bounds.depth {
            return Err(Refusal::Deep);
        }
        if let Some(refusal) = refused(&tree).or_else(|| bound_and_dropped(text)) {
            return Err(refusal);
        }
        let gives = gives(&tree);
        Ok(Self { tree, gives })
    }

    /// Returns what the expression gives, by the form of its tree.
    #[must_use]
    pub fn gives(&self) -> &Gives {
        &self.gives
    }

    /// Returns each place that the expression reads from, in the order of its tree.
    #[must_use]
    pub fn reads(&self) -> Vec<&Read> {
        self.gives.reads()
    }

    /// Returns each place at which the expression takes a value whole, and not by a key,
    /// in the order of its tree.
    #[must_use]
    pub fn whole(&self) -> Vec<Whole> {
        Places::of(&self.tree).whole
    }

    /// Returns each call that stands at the root, outside every step of a path but the
    /// first, in the order of its tree: each before the calls that its arguments hold. A
    /// function applied by `~>` with no parentheses is given null for its context, never
    /// `$`, and is not told.
    #[must_use]
    pub fn calls(&self) -> Vec<Call> {
        Places::of(&self.tree).calls
    }

    /// Returns the value of the expression over `data`, or `None` where it gives none.
    ///
    /// # Errors
    ///
    /// Returns the [`Failure`] of `JSONata`'s evaluator, or one of a value that JSON cannot
    /// hold.
    pub fn evaluate(&self, data: &Value) -> Result<Option<Value>, Failure> {
        value::evaluate(&self.tree, data.clone())
    }

    /// Returns the tree that the parse gave.
    pub(crate) fn tree(&self) -> &AstNode {
        &self.tree
    }
}

/// Returns the refusal of `text`, in which the parser found `error`: `JSONata`'s code, which
/// what it says opens with where it gives one, and the place where it stopped, none where the
/// parser's span is the whole text, as it is of a fault that its second pass finds. The parser reads no text nested more
/// than 1,000 levels, as it counts them, and says so with the code `U1002`: such a text is
/// unread, whatever its depth by [`Bounds`]'s count.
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
    let whole = text.chars().count();
    let at = parser::trace(text)
        .error_span
        .filter(|&(from, to)| (from, to) != (0, whole))
        .map(|(from, to)| from..to);
    Refusal::Unread(Unread { code, at })
}
