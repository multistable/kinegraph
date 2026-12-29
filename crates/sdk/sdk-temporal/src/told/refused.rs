// SPDX-License-Identifier: Apache-2.0
//! Why what a worker for the Temporal runner is told refuses its start, as a plain value: what it is a refusal of, which gives the command line's reason and its details (command line §5), and the sentence that says it.

use std::fmt;

/// What a worker is told refuses its start: what the refusal is of, and the sentence that says it and how it is mended. Neither repeats a path, nor what a variable or an argument holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotTold {
    /// What the refusal is of.
    pub of: Of,
    /// The sentence that says it.
    pub said: String,
}

impl fmt::Display for NotTold {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.said)
    }
}

impl std::error::Error for NotTold {}

/// What a refusal of a worker's start is of, each a reason of the command line's (command line §5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Of {
    /// A variable holds what it does not take: `invalid_variable`.
    Variable {
        /// The variable.
        variable: &'static str,
        /// What it takes.
        expected: String,
    },
    /// The code names what an argument does not take, or names none where one is needed: `invalid_argument`.
    Argument {
        /// The argument.
        argument: &'static str,
        /// What it takes.
        expected: String,
    },
    /// No space is named where a queue's name holds `{space}`: `no_space`.
    NoSpace,
}

/// Returns the refusal of the variable `variable`, which takes `expected`, that `said` says.
pub(super) fn variable(variable: &'static str, expected: &str, said: String) -> NotTold {
    NotTold {
        of: Of::Variable {
            variable,
            expected: expected.to_owned(),
        },
        said,
    }
}

/// Returns the refusal of the argument `argument` of the code, which takes `expected`, that `said` says.
pub(super) fn argument(argument: &'static str, expected: &str, said: String) -> NotTold {
    NotTold {
        of: Of::Argument {
            argument,
            expected: expected.to_owned(),
        },
        said,
    }
}
