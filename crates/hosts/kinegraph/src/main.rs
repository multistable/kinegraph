// SPDX-License-Identifier: Apache-2.0
//! The program `kinegraph`.
//!
//! It takes three commands today. `kinegraph describe` prints what the program says of itself, as one line of JSON. `kinegraph serve` reads the server's settings, and serves the same over HTTP, with the web page that shows it, the reasons for which a request is refused, and `whoami`, until a signal stops it. `kinegraph migrate` reads the same settings, and moves the store that they name forward by the program's moves, making it where it is missing; it prints the version that it left and the version that it found, none where it made the store, as one line of JSON, or says the store's refusal on one line, its reason, its details and its fix, and exits with its class: 4 where the store is refused, 7 where it does not answer (versions §3, command line §4 and §5). Settings that do not pass are refused, each refusal on a line of its own, and exit 6. A settings file that is not read is said on one line, and exits 3 where it is not there, 4 where the system refuses to read it, and 6 where it is not text or not TOML (command line §4). Any other words are refused with the commands to give, and exit 2.

mod asked;
mod deployed;
mod describe;
mod migrate;
mod route;
mod serve;
#[cfg(test)]
#[path = "../../../formats/access/tests/access/tables.rs"]
mod tables;

use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use output::Class;
use settings::{Given, NotRead, Settings, Unread};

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
        Ok(Asked::Serve(options)) => match read(&options) {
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
            Err(not_read) => return unread(&mut stderr, not_read),
        },
        Ok(Asked::Migrate(options)) => match read(&options) {
            Ok(settings) => match migrate::line(&settings) {
                Ok(line) => writeln!(stdout, "{line}")?,
                Err(refusal) => {
                    writeln!(stderr, "kinegraph: {}", migrate::said(&refusal))?;
                    return Ok(ExitCode::from(exit(refusal.code())));
                }
            },
            Err(not_read) => return unread(&mut stderr, not_read),
        },
        Err(refused) => {
            writeln!(stderr, "{refused}")?;
            return Ok(ExitCode::from(USAGE));
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// The exit status of an invocation that the program cannot read, which is no class of a refusal (command line §4).
const USAGE: u8 = 2;

/// Returns the exit status of `class` (command line §4).
const fn exit(class: Class) -> u8 {
    match class {
        Class::Generic => 1,
        Class::NotFound => 3,
        Class::Refused => 4,
        Class::Unauthenticated => 5,
        Class::InvalidInput => 6,
        Class::Transient => 7,
    }
}

/// Says on `stderr` why the settings were not read, and returns the exit class of it: the file's, or that of settings that do not pass, each refusal on a line of its own.
fn unread(stderr: &mut impl Write, not_read: NotRead) -> std::io::Result<ExitCode> {
    match not_read {
        NotRead::File(unread) => {
            writeln!(stderr, "kinegraph: {unread}")?;
            Ok(ExitCode::from(exit(class(&unread))))
        }
        NotRead::Refused(refusals) => {
            for refusal in refusals {
                writeln!(stderr, "kinegraph: {refusal}")?;
            }
            Ok(ExitCode::from(exit(Class::InvalidInput)))
        }
    }
}

/// Returns the class of a settings file that is not read: not found where it is not there, refused where the system refuses to read it, and invalid input where it is not what a start takes.
const fn class(unread: &Unread) -> Class {
    match unread {
        Unread::NoFile { path: _ } => Class::NotFound,
        Unread::ReadRefused { path: _, why: _ } => Class::Refused,
        Unread::Unreadable {
            path: _,
            why: _,
            place: _,
        } => Class::InvalidInput,
    }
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

#[cfg(test)]
mod tests {
    use output::Class;

    use super::{USAGE, exit};
    use crate::tables::{quoted, table};

    /// The page that states the command line, as the repository holds it.
    const CLI: &str = include_str!("../../../../docs/spec/cli.md");

    /// Each exit status that the program gives is the one that command line §4 gives its class, and the page's table has no other row.
    ///
    /// Scenario: the table of exit statuses of command line §4 is read, each row as its status and its code.
    ///
    /// Expected behavior:
    /// - for each of the six classes, the row whose code is the class's name gives the status that `exit` returns for it;
    /// - the row of `usage` gives `USAGE`;
    /// - the table holds no row beside those seven and the row of 0.
    #[test]
    fn each_exit_status_is_the_one_that_the_page_gives_its_class() {
        let rows = table(CLI, "| Exit | Code | Meaning |").unwrap_or_default();
        let statuses: Vec<(u8, String)> = (rows.iter().skip(1))
            .map(|cells| {
                let status = quoted(&cells[1])
                    .first()
                    .and_then(|status| status.parse().ok());
                let code = quoted(&cells[2]).first().cloned().unwrap_or_default();
                (status.unwrap_or(u8::MAX), code)
            })
            .collect();
        let mut given: Vec<(u8, String)> = (Class::ALL.into_iter())
            .map(|class| (exit(class), class.name().to_owned()))
            .collect();
        given.push((USAGE, "usage".to_owned()));
        given.push((0, "ok".to_owned()));
        given.sort();

        assert_eq!(statuses, given);
    }
}
