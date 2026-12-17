// SPDX-License-Identifier: Apache-2.0
//! The program `kinegraph`.
//!
//! It takes one command today: `kinegraph describe` prints what the program says of itself, as one line of JSON. Any other words are refused with the command to give, and exit 2.

use std::io::Write as _;
use std::process::ExitCode;

use output::Description;

#[expect(
    clippy::disallowed_methods,
    reason = "this is the one place that writes the program's output"
)]
fn main() -> std::io::Result<ExitCode> {
    let words: Vec<_> = std::env::args_os().skip(1).collect();
    if words != ["describe"] {
        let mut stderr = std::io::stderr().lock();
        writeln!(stderr, "usage: kinegraph describe")?;
        return Ok(ExitCode::from(2));
    }
    let mut stdout = std::io::stdout().lock();
    serde_json::to_writer(&mut stdout, &Description::of(env!("CARGO_PKG_VERSION")))?;
    writeln!(stdout)?;
    Ok(ExitCode::SUCCESS)
}
