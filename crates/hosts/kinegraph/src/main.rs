// SPDX-License-Identifier: Apache-2.0
//! The program `kinegraph`.
//!
//! It takes three commands today. `kinegraph describe` prints what the program says of itself, as one line of JSON. `kinegraph serve` reads the server's settings, takes the store that they name as a server serves it as it starts, making and moving it in development where it is older or not there (versions §3), and serves the same over HTTP, with the web page that shows it, the reasons for which a request is refused, and `whoami`, which reads the spaces in which something was deployed from the store, until a signal stops it; a store that it does not serve is said as `migrate` says one, and exits with its class, before it listens; an address on which another program listens, which the system does not permit, or which no interface of this machine has, is said as `listen_refused`, and exits 4; any other failure to listen is said on one line, and exits 1. `kinegraph migrate` reads the same settings, and moves the store that they name forward by the program's moves, making it where it is missing; it prints the version that it left and the version that it found, none where it made the store, as one line of JSON, or says the store's refusal on one line, its reason, its details and its fix, and exits with its class: 4 where the store is refused, 7 where it does not answer (versions §3, command line §4 and §5). Settings that do not pass are refused, each refusal on a line of its own, and exit 6. A settings file that is not read is said on one line, and exits 3 where it is not there, 4 where the system refuses to read it, and 6 where it is not text or not TOML (command line §4). Any other words are refused with the commands to give, and exit 2.

mod asked;
mod describe;
mod migrate;
mod refused;
mod route;
mod serve;
#[cfg(test)]
#[path = "../../../formats/access/tests/access/tables.rs"]
mod tables;

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use output::{Code, ProgramReason};
use settings::{Given, NotRead, Settings, Unread};

use crate::asked::Asked;
use crate::serve::{Listening, Unserved};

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
        Ok(Asked::Serve(options)) => match read(&options) {
            Ok(settings) => match serve::store(&settings) {
                Ok(store) => match Listening::start(&settings, store) {
                    Ok(listening) => {
                        writeln!(stdout, "{}", listening.ready())?;
                        listening.serve();
                    }
                    Err(Unserved::Listen(refusal)) => {
                        return refused::refused(&mut stderr, &refusal);
                    }
                    Err(unserved) => {
                        writeln!(stderr, "kinegraph: {unserved}")?;
                        return Ok(ExitCode::FAILURE);
                    }
                },
                Err(refusal) => return refused::refused(&mut stderr, &refusal),
            },
            Err(not_read) => return unread(&mut stderr, not_read),
        },
        Ok(Asked::Migrate(options)) => match read(&options) {
            Ok(settings) => match migrate::line(&settings) {
                Ok(line) => writeln!(stdout, "{line}")?,
                Err(refusal) => return refused::refused(&mut stderr, &refusal),
            },
            Err(not_read) => return unread(&mut stderr, not_read),
        },
        Err(refused) => {
            writeln!(stderr, "{refused}")?;
            return Ok(ExitCode::from(Code::Usage.exit_class()));
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Says on `stderr` why the settings were not read, and returns the exit class of it: the file's, or that of settings that do not pass, each refusal on a line of its own.
fn unread(stderr: &mut impl Write, not_read: NotRead) -> std::io::Result<ExitCode> {
    match not_read {
        NotRead::File(unread) => {
            writeln!(stderr, "kinegraph: {unread}")?;
            Ok(ExitCode::from(class(&unread)))
        }
        NotRead::Refused(refusals) => {
            for refusal in refusals {
                writeln!(stderr, "kinegraph: {refusal}")?;
            }
            Ok(ExitCode::from(Code::InvalidInput.exit_class()))
        }
    }
}

/// Returns the exit class of a settings file that is not read: that of its reason's code (command line §4, §5).
const fn class(unread: &Unread) -> u8 {
    let reason = match unread {
        Unread::NoFile(_) => ProgramReason::NoFile,
        Unread::ReadRefused(_) => ProgramReason::ReadRefused,
        Unread::Unreadable {
            details: _,
            said: _,
        } => ProgramReason::FileUnreadable,
    };
    reason.code().exit_class()
}

/// Returns the server's settings that `options` give, with the process's variables, a relative path read from the folder that the program was started in, which is asked for only then.
fn read(options: &[(&'static str, String)]) -> Result<Settings, NotRead> {
    let config = (options.iter()).find_map(|(name, path)| (*name == asked::CONFIG).then_some(path));
    let others: Vec<(&str, &str)> = (options.iter())
        .filter(|(name, _)| *name != asked::CONFIG)
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    let given = Given {
        config: config.map(Path::new),
        options: &others,
        variables: &|name| std::env::var_os(name),
        folder: &|| std::env::current_dir().ok(),
    };
    settings::read(&given)
}
