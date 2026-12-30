// SPDX-License-Identifier: Apache-2.0
//! Which runner a worker serves: the one that `KINEGRAPH_RUNNER_KIND` names, as that variable names a server's (worker §5, settings §2).
//!
//! The variable is read in its exact form, `local` or `temporal`, and is the local runner's where it is not set. Anything else, an empty value among them, refuses the start.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};

use runs::{RUNNER_KIND_VARIABLE, RUNNER_WORD, ServerRunner};

use crate::{NotStarted, Unstarted};

/// Returns the runner that `variables` name for the worker, or the local one where they name none.
///
/// # Errors
///
/// [`NotStarted`], as `invalid_variable`, where the variable holds anything but one of the two words.
pub(super) fn named(variables: &HashMap<OsString, OsString>) -> Result<ServerRunner, NotStarted> {
    let Some(told) = variables.get(OsStr::new(RUNNER_KIND_VARIABLE)) else {
        return Ok(ServerRunner::Local);
    };
    (told.to_str().and_then(ServerRunner::named)).ok_or_else(|| {
        NotStarted::new(
            format!(
                "{RUNNER_KIND_VARIABLE} holds what it does not take: set it to {RUNNER_WORD}, or unset it"
            ),
            Unstarted::InvalidVariable,
            &[("variable", RUNNER_KIND_VARIABLE), ("expected", RUNNER_WORD)],
        )
    })
}

/// Returns the refusal of a worker that is told `temporal` and is built without the feature `temporal`. It says the whole line to write, at this library's version, since `kinegraph init` writes one that holds the version alone.
#[cfg(not(feature = "temporal"))]
pub(super) fn without_its_part() -> NotStarted {
    NotStarted::new(
        format!(
            "{RUNNER_KIND_VARIABLE} is `temporal`, and this worker is built without its part for Temporal: write the line of `kinegraph-sdk` in `Cargo.toml` as `kinegraph-sdk = {{ version = \"={}\", features = [\"temporal\"] }}`, and build it again",
            env!("CARGO_PKG_VERSION")
        ),
        Unstarted::InvalidVariable,
        &[
            ("variable", RUNNER_KIND_VARIABLE),
            (
                "expected",
                "`local`, or `temporal` where the worker is built with the feature `temporal`",
            ),
        ],
    )
}
