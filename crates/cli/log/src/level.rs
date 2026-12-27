// SPDX-License-Identifier: Apache-2.0
//! The level of the program's log (command line §1 item 4): `--verbose` gives `debug` and leaves the variable unread, and `KINEGRAPH_LOG` gives one of four levels by its exact bytes, `warn` where it is empty or not set, or is refused as `invalid_variable`.

use std::ffi::OsStr;

use log::LevelFilter;
use output::InvalidVariable;

/// The program's own variable of its log's level (command line §1 item 4).
pub const VARIABLE: &str = "KINEGRAPH_LOG";

/// What a value of [`VARIABLE`] is to be, which `invalid_variable` says as `expected`: one of the four levels, or empty.
pub const EXPECTED: &str = "one of `error`, `warn`, `info` and `debug`, the least level that is written, or empty for `warn`";

/// Whether the switch `--verbose` is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verbose {
    /// It is given: the log is at `debug`, and the variable is not read.
    Given,
    /// It is not given: the variable says the level.
    NotGiven,
}

/// Returns the level of the log: `debug` where `verbose` is [`Verbose::Given`], with `variable` not asked; otherwise the level that the value of [`VARIABLE`], which `variable` gives, names, and `warn` where it gives none or an empty one.
///
/// # Errors
///
/// The details of `invalid_variable` of [`VARIABLE`], with [`EXPECTED`], where its value is none of the four levels, in another case or with white space too, or is not UTF-8.
pub fn level<'v>(
    verbose: Verbose,
    variable: impl FnOnce() -> Option<&'v OsStr>,
) -> Result<LevelFilter, InvalidVariable> {
    match verbose {
        Verbose::Given => Ok(LevelFilter::Debug),
        Verbose::NotGiven => match variable().map(OsStr::to_str) {
            Some(Some("error")) => Ok(LevelFilter::Error),
            None | Some(Some("" | "warn")) => Ok(LevelFilter::Warn),
            Some(Some("info")) => Ok(LevelFilter::Info),
            Some(Some("debug")) => Ok(LevelFilter::Debug),
            Some(Some(_) | None) => Err(InvalidVariable {
                variable: VARIABLE.to_owned(),
                expected: EXPECTED.to_owned(),
            }),
        },
    }
}
