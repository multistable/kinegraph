// SPDX-License-Identifier: Apache-2.0
//! The program's description as one line, written in one place: the command prints it and the server answers it, so that the two give the same bytes.

use output::Description;

/// Returns the program's description as one line of JSON, its line feed included.
///
/// # Errors
///
/// Where the description is not written as JSON, which would be a fault of the program.
pub(crate) fn line() -> serde_json::Result<String> {
    let described = Description::of(env!("CARGO_PKG_VERSION"), env!("CARGO_PKG_LICENSE"));
    let line = serde_json::to_string(&described)?;
    Ok(line + "\n")
}
