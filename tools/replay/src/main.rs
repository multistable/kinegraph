// SPDX-License-Identifier: Apache-2.0
//! The referee's program: `replay check <folder>` judges the folder with this engine's slots, and `replay write <folder>` adds to `passed.txt` each case that this engine answers as recorded.
//!
//! It prints each finding on standard output in the form of `finding.rs`, and on standard error what it read. It exits 0 where it found nothing, 1 where it found a fault, and 2 where it could not judge: the words ask for nothing that it does, or the folder, or what its lists held at the base, cannot be read, or `passed.txt` cannot be written.

use std::io;
use std::process::ExitCode;

/// The exit of a run whose standard output or standard error could not be written.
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
    // An error here is standard output or standard error that cannot be written: a file of the folder that cannot be is said on standard error.
    replay::run(
        &words,
        &replay::engine,
        &mut io::stdout(),
        &mut io::stderr(),
    )
    .unwrap_or(UNJUDGED)
    .into()
}
