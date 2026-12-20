// SPDX-License-Identifier: Apache-2.0
//! The referee: `replay check <folder>` reads the recorded answers of the engine that kinegraph replaces, which the folder holds under `vectors/`, and judges the folder.
//!
//! It prints each finding on standard output in the form of `finding.rs`, and on standard error what it read. It exits 0 where it found nothing, 1 where it found a fault, and 2 where it could not judge: the words ask for nothing that it does, or the folder cannot be read.
//!
//! No slot is filled yet, so every case is open: no case is asked of this engine.

mod case;
mod finding;
mod folder;
mod json;

use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

/// What the program does, as its words ask for it.
const USAGE: &str = "replay check <folder>  # judges the folder: its vectors and its lists";

/// The exit of a run that found a fault.
const FOUND: u8 = 1;

/// The exit of a run that could not judge.
const UNJUDGED: u8 = 2;

#[expect(
    clippy::disallowed_methods,
    reason = "this is the one place that writes the program's output"
)]
fn main() -> ExitCode {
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
    let [verb, root] = words else {
        writeln!(
            err,
            "replay: the words ask for nothing that it does. It does:\n{USAGE}"
        )?;
        return Ok(UNJUDGED);
    };
    if verb != "check" {
        writeln!(
            err,
            "replay: `{verb}` is no command of it. It does:\n{USAGE}"
        )?;
        return Ok(UNJUDGED);
    }
    let read = match folder::read(Path::new(root)) {
        Ok(read) => read,
        Err(unjudged) => {
            writeln!(err, "replay: {unjudged}")?;
            return Ok(UNJUDGED);
        }
    };
    for finding in &read.findings {
        writeln!(out, "{finding}")?;
    }
    let cases = read.cases.len();
    writeln!(
        err,
        "replay: {cases} cases: 0 equal, 0 unequal, {cases} open"
    )?;
    Ok(if read.findings.is_empty() { 0 } else { FOUND })
}
