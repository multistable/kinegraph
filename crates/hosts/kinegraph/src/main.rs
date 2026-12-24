// SPDX-License-Identifier: Apache-2.0
//! The program `kinegraph`.
//!
//! It reads its words against its tree ([`leaves`]), as command line §5 says, and answers each invocation with a line on standard output (command line §1, §2): a refusal of the words, the listing where it is given no word but `--human` or `--verbose`, its version for `--version`, and what `describe` answers, the program's description or the description of the leaf whose path it is given, which `<path> --help` and `--help` are answered with too. Each exits with the line's class (command line §4). Its leaves are three today. `kinegraph serve` reads the server's settings, takes the store that they name as a server serves it as it starts, making and moving it in development where it is older or not there (versions §3), and serves the same over HTTP, with the web page that shows it, the reasons for which a request is refused, and `whoami`, which reads the spaces in which something was deployed from the store, until a signal stops it; a store that it does not serve is said as `migrate` says one, and exits with its class, before it listens; an address on which another program listens, which the system does not permit, or which no interface of this machine has, is said as `listen_refused`, and exits 4; any other failure to listen is said on one line, and exits 1. `kinegraph migrate` reads the same settings, and moves the store that they name forward by the program's moves, making it where it is missing; it prints the version that it left and the version that it found, none where it made the store, as one JSON object, or says the store's refusal on one line, its reason, its details and its fix, and exits with its class: 4 where the store is refused, 7 where it does not answer (versions §3, command line §4 and §5). Settings that do not pass are refused, each refusal on a line of its own, and exit 6. A settings file that is not read is said on one line, and exits 3 where it is not there, 4 where the system refuses to read it, and 6 where it is not text or not TOML (command line §4). `kinegraph describe` is answered from the tree. A fault of the program's own, where a line is not made, is said on standard error, and exits 1.

mod describe;
mod leaves;
mod migrate;
mod refused;
mod route;
mod serve;
#[cfg(test)]
#[path = "../../../formats/access/tests/access/tables.rs"]
mod tables;

use std::ffi::OsString;
use std::fmt::Display;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use cli_runtime::{Asked, Printed, Tree};
use output::{Code, LeafDescription, Line, PROGRAM, ProgramReason};
use serde_json::{Map, Value};
use settings::{Given, NotRead, Settings, Unread};

use crate::leaves::{CONFIG, Leaf};
use crate::serve::{Listening, Unserved};

#[expect(
    clippy::disallowed_methods,
    reason = "this is the one place that writes the program's output"
)]
fn main() -> std::io::Result<ExitCode> {
    let words: Vec<OsString> = std::env::args_os().skip(1).collect();
    let mut stdout = std::io::stdout();
    let mut stderr = std::io::stderr();
    let tree = match leaves::tree() {
        Ok(tree) => tree,
        Err(fault) => return faulted(&mut stderr, fault),
    };
    let invocation = match cli_runtime::read(&tree, &words) {
        Ok(invocation) => invocation,
        Err(misread) => return printed(misread.line(), &mut stdout, &mut stderr),
    };
    match invocation.asked() {
        Asked::Run {
            leaf,
            args: Ok(args),
        } => run(&tree, leaf, args, &mut stdout, &mut stderr),
        Asked::Run {
            leaf: _,
            args: Err(misread),
        }
        | Asked::Refused(misread) => printed(misread.line(), &mut stdout, &mut stderr),
        Asked::Help(path) => {
            let name = (!path.is_empty()).then(|| path.join(" "));
            described(&tree, name.as_deref(), &mut stdout, &mut stderr)
        }
        Asked::Listing(words) => printed(
            cli_runtime::listing_line(&tree, words),
            &mut stdout,
            &mut stderr,
        ),
        Asked::Version => printed(
            cli_runtime::version_line(env!("CARGO_PKG_VERSION")),
            &mut stdout,
            &mut stderr,
        ),
    }
}

/// Runs `leaf` of `tree` with `args`, and returns the exit that the program ends with.
fn run(
    tree: &Tree,
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> std::io::Result<ExitCode> {
    let options = || {
        (leaves::options())
            .filter_map(|option| {
                let value = args.get(&leaves::member(option)).and_then(Value::as_str);
                value.map(|value| (option, value.to_owned()))
            })
            .collect::<Vec<_>>()
    };
    match Leaf::of(&leaf.leaf().path) {
        Some(Leaf::Describe) => {
            let name = args.get("name").and_then(Value::as_str);
            described(tree, name, stdout, stderr)
        }
        Some(Leaf::Serve) => serve(&options(), stdout, stderr),
        Some(Leaf::Migrate) => migrate(&options(), stdout, stderr),
        None => faulted(
            stderr,
            "the tree holds a leaf that the program does not run",
        ),
    }
}

/// Prints the line of what `describe` answers for `name`, or of its refusal, and returns the exit that the program ends with.
fn described(
    tree: &Tree,
    name: Option<&str>,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> std::io::Result<ExitCode> {
    match cli_runtime::describe(tree, describe::program(), name) {
        Ok(found) => printed(cli_runtime::description_line(tree, &found), stdout, stderr),
        Err(misread) => printed(misread.line(), stdout, stderr),
    }
}

/// Prints `made`, the line where it was made, and returns the exit that the program ends with: the line's, where it was written or the system refused the write, which is said on `stderr`; and 1 where the line was not made or not written as JSON, which is a fault of the program.
fn printed(
    made: Result<Line, impl Display>,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> std::io::Result<ExitCode> {
    let line = match made {
        Ok(line) => line,
        Err(fault) => return faulted(stderr, fault),
    };
    match cli_runtime::print(&line, stdout) {
        Ok(Printed::Written { exit }) => Ok(ExitCode::from(exit)),
        Ok(Printed::Refused { exit, error }) => {
            writeln!(stderr, "{PROGRAM}: the line was not written: {error}")?;
            Ok(ExitCode::from(exit))
        }
        Err(unwritten) => faulted(stderr, unwritten),
    }
}

/// Says `fault`, a fault of the program's own, on `stderr`, and returns the exit 1.
fn faulted(stderr: &mut impl Write, fault: impl Display) -> std::io::Result<ExitCode> {
    writeln!(stderr, "{PROGRAM}: {fault}")?;
    Ok(ExitCode::FAILURE)
}

/// Starts a server with the settings that `options` give, and returns the exit that the program ends with once it stops or does not start.
fn serve(
    options: &[(&'static str, String)],
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> std::io::Result<ExitCode> {
    let settings = match read(options) {
        Ok(settings) => settings,
        Err(not_read) => return unread(stderr, not_read),
    };
    let store = match serve::store(&settings) {
        Ok(store) => store,
        Err(refusal) => return refused::refused(stderr, &refusal),
    };
    match Listening::start(&settings, store) {
        Ok(listening) => {
            writeln!(stdout, "{}", listening.ready())?;
            listening.serve();
            Ok(ExitCode::SUCCESS)
        }
        Err(Unserved::Listen(refusal)) => refused::refused(stderr, &refusal),
        Err(unserved) => faulted(stderr, unserved),
    }
}

/// Moves the store that the settings that `options` give name, and returns the exit that the program ends with.
fn migrate(
    options: &[(&'static str, String)],
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> std::io::Result<ExitCode> {
    let settings = match read(options) {
        Ok(settings) => settings,
        Err(not_read) => return unread(stderr, not_read),
    };
    match migrate::migrated(&settings).map(|migrated| serde_json::to_string(&migrated)) {
        Ok(Ok(line)) => {
            writeln!(stdout, "{line}")?;
            Ok(ExitCode::SUCCESS)
        }
        Ok(Err(fault)) => faulted(stderr, fault),
        Err(refusal) => refused::refused(stderr, &refusal),
    }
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
    let config = (options.iter()).find_map(|(name, path)| (*name == CONFIG).then_some(path));
    let others: Vec<(&str, &str)> = (options.iter())
        .filter(|(name, _)| *name != CONFIG)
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
