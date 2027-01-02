// SPDX-License-Identifier: Apache-2.0
//! A refusal's code: which of seven kinds a refusal of the program's is, which sets the exit class (command line §4).
//!
//! Six of the seven are the API's six classes by the same names, and a server's problem keeps its class, so [`Code`] is made from a [`Class`] and never fails. `usage` is the command line's own. The seven are closed (command line §3), so a code is read from its name, and a name that is none of them is refused.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::Class;

/// Which of seven kinds a refusal is, written as the `code` of the line's `error`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Code {
    /// A failure that no other code describes: a fault of the program's or of a server's own, a scenario that does not pass, a check of `doctor` that fails, and a lock file that `kinds lock --check` finds stale.
    Generic,
    /// The invocation, or a variable that the program reads, is not in a form that the leaf takes.
    Usage,
    /// What the leaf was asked about is not there.
    NotFound,
    /// What was asked may not be done as things stand.
    Refused,
    /// The server wants a credential, or a good one.
    Unauthenticated,
    /// A file or a value that the leaf was given is not what the leaf takes.
    InvalidInput,
    /// The leaf could not finish, and the same invocation may succeed later.
    Transient,
}

impl Code {
    /// Every code, in the order of the page's table, which is the order of their exit classes.
    pub const ALL: [Self; 7] = [
        Self::Generic,
        Self::Usage,
        Self::NotFound,
        Self::Refused,
        Self::Unauthenticated,
        Self::InvalidInput,
        Self::Transient,
    ];

    /// Returns the code's name, as the line's `error` writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Generic => "generic",
            Self::Usage => "usage",
            Self::NotFound => "not_found",
            Self::Refused => "refused",
            Self::Unauthenticated => "unauthenticated",
            Self::InvalidInput => "invalid_input",
            Self::Transient => "transient",
        }
    }

    /// Returns the exit class of a refusal of the code: the number that the program ends with. A result ends with `0`, which no code has.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_output::{Class, Code};
    ///
    /// assert_eq!(Code::from(Class::NotFound).exit_class(), 3);
    /// assert_eq!((Code::Usage.name(), Code::Usage.exit_class()), ("usage", 2));
    /// ```
    #[must_use]
    pub const fn exit_class(self) -> u8 {
        match self {
            Self::Generic => 1,
            Self::Usage => 2,
            Self::NotFound => 3,
            Self::Refused => 4,
            Self::Unauthenticated => 5,
            Self::InvalidInput => 6,
            Self::Transient => 7,
        }
    }
}

impl From<Class> for Code {
    /// Returns the code of the class's own name: a server's problem keeps its class (command line §5).
    fn from(class: Class) -> Self {
        match class {
            Class::Unauthenticated => Self::Unauthenticated,
            Class::NotFound => Self::NotFound,
            Class::InvalidInput => Self::InvalidInput,
            Class::Refused => Self::Refused,
            Class::Transient => Self::Transient,
            Class::Generic => Self::Generic,
        }
    }
}
