// SPDX-License-Identifier: Apache-2.0
//! A program that stands in for a worker's program in the tests of `kinds lock`: what it writes, and how it ends, are given by its words.
//!
//! Its words are `print <file> [<mark>]` or `say <status> [<line>...]`, and then `--manifests`, which the leaf adds last; given anything else, it ends with status 2 and says so on standard error. `print` writes the bytes of the file on standard output, whatever they are, makes the file `<mark>` where one is given, so that a test can tell that it ran, and ends with status 0. `say` writes each line on standard error, ended by a line feed, and ends with the status given.

use std::io::Write as _;
use std::process::ExitCode;

#[expect(
    clippy::disallowed_methods,
    reason = "a program's `main` writes its own streams"
)]
fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
    let Some((last, words)) = words.split_last() else {
        return refused(&mut err);
    };
    if last != "--manifests" {
        return refused(&mut err);
    }
    match words {
        [mode, file, rest @ ..] if mode == "print" && rest.len() <= 1 => {
            let Ok(bytes) = std::fs::read(file) else {
                return ExitCode::from(3);
            };
            if let Some(mark) = rest.first()
                && std::fs::write(mark, b"").is_err()
            {
                return ExitCode::from(3);
            }
            if out.write_all(&bytes).is_err() {
                return ExitCode::from(3);
            }
            ExitCode::SUCCESS
        }
        [mode, status, lines @ ..] if mode == "say" => {
            for line in lines {
                if writeln!(err, "{line}").is_err() {
                    return ExitCode::from(3);
                }
            }
            status
                .parse::<u8>()
                .map_or(ExitCode::from(2), ExitCode::from)
        }
        _ => refused(&mut err),
    }
}

/// Says on `err` that the words are none that the program takes, and returns the status 2.
fn refused(err: &mut impl std::io::Write) -> ExitCode {
    // A test reads the status; what is said here is for whoever reads the stream.
    let _ = writeln!(
        err,
        "stand_in: give `print <file> [<mark>]` or `say <status> [<line>...]`, then `--manifests`"
    );
    ExitCode::from(2)
}
