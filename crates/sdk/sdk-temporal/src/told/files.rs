// SPDX-License-Identifier: Apache-2.0
//! The two files that a worker for the Temporal runner is told, each found where the worker starts, and refused where TLS is off or this machine cannot open it (settings §4).

use std::fmt;
use std::path::{Path, PathBuf};

use reach::{Probed, probed};
use runs::{TEMPORAL_API_KEY_FILE_VARIABLE, TEMPORAL_CA_VARIABLE, TEMPORAL_TLS_VARIABLE};

use super::refused::{NotTold, argument, variable};

/// What a file is where TLS is off, as a refusal of one says it.
const OFF: &str = "no file where TLS is `false`";

/// A file that a row of settings §2 names: its variable, its argument in the code, and what a refusal says of it.
pub(super) struct Row {
    /// The variable.
    variable: &'static str,
    /// The argument.
    argument: &'static str,
    /// What the row takes, where TLS is on.
    takes: &'static str,
    /// Why it takes none where TLS is off.
    off: &'static str,
}

/// The row of the file of certificates.
pub(super) const CA: Row = Row {
    variable: TEMPORAL_CA_VARIABLE,
    argument: "ca",
    takes: "a file of certificates that this machine reads",
    off: "the file of certificates verifies Temporal's certificate over TLS, which this worker does not speak to Temporal",
};

/// The row of the file of the API key.
pub(super) const API_KEY_FILE: Row = Row {
    variable: TEMPORAL_API_KEY_FILE_VARIABLE,
    argument: "api_key_file",
    takes: "a file of the API key that this machine reads",
    off: "the API key is sent to Temporal over TLS alone, which this worker does not speak to Temporal",
};

/// Whether the worker speaks TLS to Temporal, and where it does not, what says so, which is what turns it on.
#[derive(Clone, Copy)]
pub(super) enum Spoken {
    /// It speaks TLS.
    Tls,
    /// The code names TLS as `false`, so its variable is not read.
    OffByTheCode,
    /// TLS's variable says `false`, or says nothing and the row's default does.
    OffByTheVariable,
}

/// Why this machine cannot open a file that the worker is told, in words that never repeat its path.
enum Unopened {
    /// Nothing is there.
    Missing,
    /// Its path is relative, and there is no folder to read it from.
    NoFolder,
    /// What is there is not read as a file, for this cause.
    Unreadable(String),
}

impl fmt::Display for Unopened {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Missing => "it is not there",
            Self::NoFolder => {
                "its path is relative, and the folder that the program runs in is gone"
            }
            Self::Unreadable(why) => why,
        })
    }
}

/// How the files that a worker is told are found.
pub(super) struct Files<'a> {
    /// Whether the worker speaks TLS to Temporal.
    pub(super) tls: Spoken,
    /// Gives the folder from which a relative path is read.
    pub(super) folder: &'a dyn Fn() -> Option<PathBuf>,
}

impl Files<'_> {
    /// Returns the file that the variable of `row` names, by `path`, where it names one.
    ///
    /// # Errors
    ///
    /// [`NotTold`] of the variable where TLS is off, or the machine cannot open the file.
    pub(super) fn told(&self, path: Option<&Path>, row: &Row) -> Result<Option<PathBuf>, NotTold> {
        let Some(path) = path else {
            return Ok(None);
        };
        let on = match self.tls {
            Spoken::Tls => {
                return self.opened(path).map(Some).map_err(|why| {
                    let said =
                        format!("the file that {} names cannot be read: {why}", row.variable);
                    variable(row.variable, row.takes, said)
                });
            }
            Spoken::OffByTheCode => "name `tls` as `true`".to_owned(),
            Spoken::OffByTheVariable => format!("set {TEMPORAL_TLS_VARIABLE} to `true`"),
        };
        let said = format!("unset {}, or {on}: {}", row.variable, row.off);
        Err(variable(row.variable, OFF, said))
    }

    /// Returns the file that the code names for `row`, by `path`, where it names one.
    ///
    /// # Errors
    ///
    /// [`NotTold`] of the argument where TLS is off, or the machine cannot open the file.
    pub(super) fn named(&self, path: Option<&Path>, row: &Row) -> Result<Option<PathBuf>, NotTold> {
        let Some(path) = path else {
            return Ok(None);
        };
        match self.tls {
            Spoken::Tls => self.opened(path).map(Some).map_err(|why| {
                let said = format!(
                    "the file that `{}` names cannot be read: {why}",
                    row.argument
                );
                argument(row.argument, row.takes, said)
            }),
            Spoken::OffByTheCode | Spoken::OffByTheVariable => {
                let said = format!(
                    "drop `{}`, or name `tls` as `true`: {}",
                    row.argument, row.off
                );
                Err(argument(row.argument, OFF, said))
            }
        }
    }

    /// Returns the file at `path`, by a path that holds in any folder, where this machine can open it, or why it cannot.
    fn opened(&self, path: &Path) -> Result<PathBuf, Unopened> {
        match probed(path, self.folder) {
            Probed::Readable(file) => Ok(file),
            Probed::Missing(_) => Err(Unopened::Missing),
            Probed::NoFolder => Err(Unopened::NoFolder),
            Probed::Unreadable(why) => Err(Unopened::Unreadable(why)),
        }
    }
}
