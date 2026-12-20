// SPDX-License-Identifier: Apache-2.0
//! The program `kinegraph`.
//!
//! It takes two commands today. `kinegraph describe` prints what the program says of itself, as one line of JSON. `kinegraph serve` serves the same over HTTP, with the web page that shows it, the reasons for which a request is refused, and `whoami`, until a signal stops it. Any other words are refused with the commands to give, and exit 2.

mod asked;
mod deployed;
mod describe;
mod route;
mod serve;
#[cfg(test)]
#[path = "../../../formats/access/tests/access/tables.rs"]
mod tables;

use std::io::Write as _;
use std::process::ExitCode;

use crate::asked::Asked;
use crate::serve::Listening;

#[expect(
    clippy::disallowed_methods,
    reason = "this is the one place that writes the program's output"
)]
fn main() -> std::io::Result<ExitCode> {
    let words: Vec<_> = std::env::args_os().skip(1).collect();
    let mut stdout = std::io::stdout();
    let mut stderr = std::io::stderr();
    match Asked::read(&words) {
        Ok(Asked::Describe) => stdout.write_all(describe::line()?.as_bytes())?,
        Ok(Asked::Serve(address)) => match Listening::start(address) {
            Ok(listening) => {
                writeln!(stdout, "{}", listening.ready())?;
                listening.serve();
            }
            Err(unserved) => {
                writeln!(stderr, "kinegraph: {unserved}")?;
                return Ok(ExitCode::FAILURE);
            }
        },
        Err(refused) => {
            writeln!(stderr, "{refused}")?;
            return Ok(ExitCode::from(2));
        }
    }
    Ok(ExitCode::SUCCESS)
}
