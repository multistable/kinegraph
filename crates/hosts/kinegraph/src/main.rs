// SPDX-License-Identifier: Apache-2.0
//! The program `kinegraph`.
//!
//! It reads its words against its tree ([`leaves`]), as command line §5 says, and answers each invocation with a line on standard output (command line §1, §2): a refusal of the words, the listing where it is given no word but `--human` or `--verbose`, its version for `--version`, and what `describe` answers, the program's description or the description of the leaf whose path it is given, which `<path> --help` and `--help` are answered with too. Each exits with the line's class (command line §4). Its leaves are three today. `kinegraph serve` reads the server's settings, takes the store that they name as a server serves it as it starts, making and moving it in development where it is older or not there (versions §3), and serves the same over HTTP, with the web page that shows it, the reasons for which a request is refused, and `whoami`, which reads the spaces in which something was deployed from the store, until a signal stops it. It writes its events: `ready`, with where it listens, a `heartbeat` after each 15 seconds in which nothing else was written, and `end`, once a signal stops it, and exits 0. A store that it does not serve, or an address on which another program listens, which the system does not permit, or which no interface of this machine has, is the line of its refusal, before it listens; any other failure to listen or to run is said on one line on standard error, and exits 1, since no reason names it. `kinegraph migrate` reads the same settings, and moves the store that they name forward by the program's moves, making it where it is missing; its result is the version that it left and the version that it found, none where it made the store, or the line of the store's refusal, which exits 4 where the store is refused and 7 where it does not answer (versions §3, command line §4 and §5). Settings that the two do not take are the line of their refusal too: `settings_refused`, with every setting that does not pass, which exits 6, or the file's, which exits 3 where it is not there, 4 where the system refuses to read it, and 6 where it is not text or not TOML. A refusal of a leaf's own is followed by the leaf's description, then by the program's. `kinegraph describe` is answered from the tree. A fault of the program's own, where a line is not made, is said on standard error, and exits 1.

mod describe;
mod leaves;
mod migrate;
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
use output::{
    End, Ended, Event, Heartbeat, LeafDescription, Line, PROGRAM, ProgramRefusal, Unwritten,
};
use serde_json::{Map, Value};
use settings::{Given, NotRead, Settings};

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
        Some(Leaf::Serve) => serve(leaf, args, &options(), stdout, stderr),
        Some(Leaf::Migrate) => migrate(leaf, args, &options(), stdout, stderr),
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

/// Starts `leaf`, the server, with `args` and the settings that `options` give, and returns the exit that the program ends with once it stops or does not start: its events where it starts, `ready`, a `heartbeat` after each 15 seconds in which nothing else was written, and `end` once a signal stops it; the line of its refusal where its settings, its store or the address refuse it; and one line on `stderr` for a failure that no reason names.
fn serve(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    options: &[(&'static str, String)],
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> std::io::Result<ExitCode> {
    let refused = |refusal: ProgramRefusal| cli_runtime::refusal_line(leaf, args, &refusal);
    let settings = match read(options) {
        Ok(settings) => settings,
        Err(not_read) => return printed(refused(not_read.into()), stdout, stderr),
    };
    let store = match serve::store(&settings) {
        Ok(store) => store,
        Err(refusal) => return printed(refused(refusal), stdout, stderr),
    };
    let listening = match Listening::start(&settings, store) {
        Ok(listening) => listening,
        Err(Unserved::Listen(refusal)) => return printed(refused(refusal), stdout, stderr),
        Err(Unserved::Failed(failed)) => return faulted(stderr, failed),
    };
    let ready = cli_runtime::ready_event(leaf, listening.readied());
    if let Err(unwritten) = told(&ready, stdout, stderr) {
        return faulted(stderr, unwritten);
    }
    let heartbeat = Event::Heartbeat(Heartbeat { untrusted: false });
    listening.serve(|| {
        if let Err(unwritten) = told(&heartbeat, stdout, stderr) {
            warned(stderr, unwritten);
        }
    });
    let end = End::new(Ended::Well, Vec::new()).map(Event::End);
    match end.map(|end| told(&end, stdout, stderr)) {
        Ok(Ok(())) => {}
        Ok(Err(unwritten)) => warned(stderr, unwritten),
        Err(unmade) => warned(stderr, unmade),
    }
    Ok(ExitCode::SUCCESS)
}

/// Writes `event` on `stdout`, and says on `stderr` where the system refuses the write: a leaf that stays goes on then, since its exit is the authority (command line §1).
///
/// # Errors
///
/// [`Unwritten`] where the event is not made into its text, which is a fault of the program: nothing is written then.
fn told(event: &Event, stdout: &mut impl Write, stderr: &mut impl Write) -> Result<(), Unwritten> {
    if let Err(error) = cli_runtime::print_event(event, stdout)? {
        warned(stderr, format!("the event was not written: {error}"));
    }
    Ok(())
}

/// Says `warning` on `stderr`, where the system lets it be written: nothing else can be done where it does not.
fn warned(stderr: &mut impl Write, warning: impl Display) {
    let _written = writeln!(stderr, "{PROGRAM}: {warning}");
}

/// Moves the store that the settings that `options` give name, as `leaf` with `args`, and returns the exit that the program ends with: the line of its result, or of its refusal.
fn migrate(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    options: &[(&'static str, String)],
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> std::io::Result<ExitCode> {
    let migrated = read(options)
        .map_err(ProgramRefusal::from)
        .and_then(|settings| migrate::migrated(&settings));
    match migrated {
        Ok(migrated) => printed(
            cli_runtime::result_line(leaf, args, &migrated),
            stdout,
            stderr,
        ),
        Err(refusal) => printed(
            cli_runtime::refusal_line(leaf, args, &refusal),
            stdout,
            stderr,
        ),
    }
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
