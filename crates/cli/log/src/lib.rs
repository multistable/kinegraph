// SPDX-License-Identifier: Apache-2.0
//! The program's log on its standard error (command line §1 item 4, security §4): its level, the logger that writes it, and the word that says the kind of an error that the system gave.
//!
//! [`level`] judges the level: `--verbose` gives `debug`, and the variable [`VARIABLE`], `KINEGRAPH_LOG`, is then not read; otherwise the variable gives `error`, `warn`, `info` or `debug` by its exact bytes, and `warn` where it is empty or not set, and any other value is refused as `invalid_variable`, whose `expected` names the four. No other variable, such as `RUST_LOG`, is read. The line of the refusal is the caller's to make, where it makes its lines.
//!
//! A [`Logger`] writes each record of the program's own at its level or above as one JSON object on a line: `at`, the instant that the function that it is handed gives, `level`, and `text`, what happened, its texts escaped as the command line's line escapes them (command line §10). The program's own records are those whose target is the program's, `kinegraph`, or a crate of its, `kinegraph_<crate>`; what a library writes of itself is not written. [`install`] makes it the logger of the process, at `warn` until the level is judged ([`Installed::set_level`]).
//!
//! [`kind_of`] says the kind of an error that the system gave as one word of a closed set, [`KINDS`] and [`OTHER`], and never the system's own text or number.

mod kind;
mod level;
mod logger;

pub use kind::{KINDS, OTHER, kind_of};
pub use level::{EXPECTED, VARIABLE, Verbose, level};
pub use logger::{Installed, Logger, NotInstalled, install};
