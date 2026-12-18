// SPDX-License-Identifier: Apache-2.0
//! The repository's own tool, run by `cargo xtask <command>`.
//!
//! `cargo xtask verify` is the one command that judges a change. It runs the checks that `members.toml` lists, reads what each tool prints, and says every fault in one form: the rule, the place, what is wrong and what to do. `cargo xtask doctor` puts the tools that the checks run in the checkout's own folder.

mod asked;
mod doctor;
mod explain;
mod finding;
mod guides;
mod land;
mod map;
mod members;
mod pins;
mod reports;
mod shape;
mod tool;
mod verdict;
mod verify;

use std::io::{self, Write};
use std::process::ExitCode;

use crate::asked::{Asked, COMMANDS};

/// The exit of a run that could not judge: a tool failed, or the words ask for nothing.
const UNJUDGED: u8 = 2;

#[expect(
    clippy::disallowed_methods,
    reason = "this is the one place that writes the tool's output"
)]
fn main() -> ExitCode {
    // A word that is not Unicode is read with a stand-in, and so refused as a word that is not known.
    let words: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|word| word.to_string_lossy().into_owned())
        .collect();
    // An error here is an output that cannot be written, and never a finding.
    run(&words, &mut io::stdout(), &mut io::stderr())
        .unwrap_or(UNJUDGED)
        .into()
}

/// Does what `words` ask for, and returns the exit.
fn run(words: &[String], out: &mut impl Write, err: &mut impl Write) -> io::Result<u8> {
    match asked::read(words) {
        Ok(Asked::List) => writeln!(out, "{COMMANDS}").map(|()| 0),
        Ok(Asked::Verify(asked)) => verify::run(&asked, out, err),
        Ok(Asked::Doctor(asked)) => doctor::run(asked, out, err),
        Ok(Asked::Folders(most, folders)) => shape::folders(most, &folders, out),
        Ok(Asked::Lints(folders)) => shape::lints(&folders, out),
        Ok(Asked::Explain(rule)) => explain::run(&rule, out, err),
        Ok(Asked::Verdict(needs)) => verdict::run(&needs, out, err),
        Ok(Asked::Guides) => guides::check(out, err),
        Ok(Asked::Words) => guides::words::check(out, err),
        Ok(Asked::Map(pathspecs)) => map::check(&pathspecs, out, err),
        Ok(Asked::Land(asked)) => land::run(&asked, out, err),
        Err(refused) => {
            writeln!(err, "xtask: {refused}. The commands:\n{COMMANDS}").map(|()| UNJUDGED)
        }
    }
}
