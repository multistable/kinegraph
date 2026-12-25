// SPDX-License-Identifier: Apache-2.0
//! The program's description: what `kinegraph describe` gives under `program`, and what a server answers at `GET /v1/describe` (command line §7).
//!
//! It holds the four fields that a server answers today. The page's table names four more, `editions`, `store`, `leaves` and `options`, which join it with the server that answers them, since `GET /v1/describe` answers what its schema states.

use schemars::JsonSchema;
use serde::Serialize;

use crate::Context;

/// The program's name: what it says of itself first, and what opens every invocation that a line names.
pub const PROGRAM: &str = "kinegraph";

/// What the program says of itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Program {
    /// The program's name.
    pub name: &'static str,
    /// The program's version.
    pub version: &'static str,
    /// The program's licence, as an SPDX licence expression.
    pub licence: &'static str,
    /// The contexts that the program is designed in, from the top down. One is listed before it has code.
    pub contexts: &'static [Context],
}

impl Program {
    /// Returns the description of the program at `version`, under the SPDX licence expression `licence`.
    ///
    /// # Examples
    ///
    /// ```
    /// let described = kinegraph_output::Program::of("1.2.3", "Apache-2.0");
    /// assert_eq!(
    ///     (described.name, described.version, described.licence),
    ///     ("kinegraph", "1.2.3", "Apache-2.0")
    /// );
    /// ```
    #[must_use]
    pub const fn of(version: &'static str, licence: &'static str) -> Self {
        Self {
            name: PROGRAM,
            version,
            licence,
            contexts: &Context::ALL,
        }
    }
}
