// SPDX-License-Identifier: Apache-2.0
//! The program's description, made in one place: `describe` answers it in its line under `program`, and the server answers it at `GET /v1/describe`, so that the two give the same bytes.

use output::Program;

/// Returns the program's description.
pub(crate) const fn program() -> Program {
    Program::of(env!("CARGO_PKG_VERSION"), env!("CARGO_PKG_LICENSE"))
}

/// Returns the program's description as the server answers it: JSON, ended by one line feed.
///
/// # Errors
///
/// Where the description is not written as JSON, which would be a fault of the program.
pub(crate) fn body() -> serde_json::Result<String> {
    let body = serde_json::to_string(&program())?;
    Ok(body + "\n")
}
