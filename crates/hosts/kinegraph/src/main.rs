// SPDX-License-Identifier: Apache-2.0
//! The program `kinegraph`.
//!
//! It takes two commands today. `kinegraph describe` prints what the program says of itself, as one line of JSON. `kinegraph serve` reads the server's settings, and serves the same over HTTP, with the web page that shows it, the reasons for which a request is refused, and `whoami`, until a signal stops it. Settings that do not pass are refused, each refusal on a line of its own, and exit 2. Any other words are refused with the commands to give, and exit 2.

mod asked;
mod deployed;
mod describe;
mod route;
mod serve;
#[cfg(test)]
#[path = "../../../formats/access/tests/access/tables.rs"]
mod tables;

use std::io::Write as _;
use std::path::Path;
use std::process::ExitCode;

use settings::{Given, NotRead, Settings};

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
        Ok(Asked::Serve(options)) => match read(&options)? {
            Ok(settings) => match Listening::start(&settings) {
                Ok(listening) => {
                    writeln!(stdout, "{}", listening.ready())?;
                    listening.serve();
                }
                Err(unserved) => {
                    writeln!(stderr, "kinegraph: {unserved}")?;
                    return Ok(ExitCode::FAILURE);
                }
            },
            Err(NotRead::File(unread)) => {
                writeln!(stderr, "kinegraph: {unread}")?;
                return Ok(ExitCode::from(2));
            }
            Err(NotRead::Refused(refusals)) => {
                for refusal in refusals {
                    writeln!(stderr, "kinegraph: {refusal}")?;
                }
                return Ok(ExitCode::from(2));
            }
        },
        Err(refused) => {
            writeln!(stderr, "{refused}")?;
            return Ok(ExitCode::from(2));
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Returns the server's settings that `options` give, with the process's variables, a relative path read from the folder that the program was started in.
///
/// # Errors
///
/// Where the folder that the program was started in is not known.
fn read(options: &[(&'static str, String)]) -> std::io::Result<Result<Settings, NotRead>> {
    let folder = std::env::current_dir()?;
    let config = (options.iter()).find_map(|(name, path)| (*name == "--config").then_some(path));
    let others: Vec<(&str, &str)> = (options.iter())
        .filter(|(name, _)| *name != "--config")
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    let given = Given {
        config: config.map(Path::new),
        options: &others,
        variables: &|name| std::env::var_os(name),
        folder: &folder,
    };
    Ok(settings::read(&given))
}
