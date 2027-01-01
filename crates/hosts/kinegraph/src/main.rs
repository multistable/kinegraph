// SPDX-License-Identifier: Apache-2.0
//! The program `kinegraph`.
//!
//! It reads its words against its tree ([`leaves`]), as command line §5 says, and answers each invocation with a line on standard output (command line §1, §2): a refusal of the words, the listing where it is given no word but `--human` or `--verbose`, its version for `--version`, and what `describe` answers, the program's description, or what a name of the six kinds of command line §7 means: a leaf's description with the senses of its words, or a name's senses, read from the pages of the specification that the program holds ([`names`]); `<path> --help` and `--help` are answered as `describe` is. Each exits with the line's class (command line §4). Its leaves are eighteen. `kinegraph init` writes a new project in a new folder under the one in which it was started, through `cli_init`, and its line is the folder and the files that it wrote, with `kinegraph test`, then `kinegraph dev`, of the folder as its next actions, or its refusal. `kinegraph convert` writes the file of this format that a document, or a scenario, of the format before this one becomes, through `cli_convert`, and its line is the two files with what may mean something else in the new one and what was left as it stood, as much of the two as fits, with `kinegraph check`, or `kinegraph test`, of the new file as its next action, or the file of `--out` that holds it whole, or its refusal; of a file of this format, which is converted no further, it is the file and what it is. `kinegraph check` checks each document of the files and folders that it is given, where it is, beside the lock file of its own folder, through `cli_graphs`, and its line is how many documents it checked, or its refusal: what it met as it read, or `document_refused` with the check's findings. `kinegraph test` rehearses each scenario of the files and folders that it is given, against the document that it names, through `cli_rehearsals`, and its line is how many passed, with `kinegraph dev` as its next action of the folder that its one path names, or that it was started in where it is given none, where that folder is a project, or its refusal: what it met as it read, `scenario_refused` with every scenario that does not fit, or `not_passed` with every one that does not pass; what this build does not carry out of a scenario, and a fault of the program's own, are said on one line on standard error, naming the scenario's file, and exit 1, with nothing on standard output. `kinegraph dev` serves a project's folder on this machine while its author works on it, through `cli_dev`: it takes its folder, and is refused at once where it cannot take it, then reads its settings as `serve` does, but that `production` is refused, then reads the project file and the folder's documents, then makes the watcher of the folder, then the store, and listens as `serve` does; it brings the server to what the folder states, and again after each change, starting the workers' programs, and writes its events, `ready` with where it listens and how to start a run, its own six, `heartbeat` and `end`. `kinegraph kinds lock` writes a project's lock file from the manifests that its workers' programs give, through `cli_graphs`, or with `--check` judges it and writes nothing, and its line is the file, how many manifests it holds and whether it wrote it, or its refusal; `kinegraph kinds list` and `kinegraph kinds show` read the manifests that the check holds a folder's documents to, and their lines are a page of as many as fit, with a next action that asks for the page after it, and one manifest whole, or its digest and where it comes from alone where it does not fit, or the file of `--out` that holds it. `kinegraph runs start`, `kinegraph runs read` and `kinegraph runs message` ask a server, each with one call that `cli_runs` makes, and `kinegraph runs wait` with the calls of `read` that it makes until the run has ended: each value is judged by its form as its word is read; the variables of command line §6 are judged first, before `--help` is answered, as `invalid_variable`, reading none whose option the words give; then the words, then what the leaf is told, by which the program makes its client once, and the leaf, given the client and the files, reads its files and makes its calls within its time; the program writes the file of `--out` and the line. `kinegraph releases plan` and `kinegraph releases deploy` do what `check` and `test` do of a folder, through `cli_releases`, then plan or make its deployment, and `kinegraph releases deployment` reads one by its number, each told and run so too. `kinegraph serve` reads the server's settings, takes the store that they name as a server serves it as it starts, making and moving it in development where it is older or not there (versions §3), goes on with the runs that the store holds, through the runner that the settings name, the local runner (local §6) or the Temporal runner (temporal §1), and serves over HTTP, with the web page that shows it, the reasons for which a request is refused, `whoami`, which reads the spaces in which something was deployed from the store, and the calls in a space, runs' `start`, `read` and `message`, the worker's `take`, `beat` and `settle`, which a server of the Temporal runner does not serve, and releases' `deploy`, `plan` and `deployment`, until a signal stops it. This build reads neither `runner.temporal.worker_deployment` nor `runner.temporal.build`. It writes its events: `ready`, with where it listens, a `heartbeat` after each 15 seconds in which nothing else was written, and `end`, once a signal stops it, and exits 0; where the Temporal runner's serving ends by itself, so that its runner can carry out no command of its runs, the server ends, and `end` holds the refusal `runner_refused`, with what the runner said, and it exits with that refusal's class. What it serves never waits on its standard output: a `heartbeat` that cannot be written at once is not written, `end` is written once the events before it are, and the program waits for it no longer than one second, and once the system refuses a write, it says so once on standard error and writes no event more. A store that it does not serve, or an address on which another program listens, which the system does not permit, or which no interface of this machine has, is the line of its refusal, before it listens; any other failure to listen or to run is said on one line on standard error, and exits 1, since no reason names it. `kinegraph migrate` reads the same settings, and moves the store that they name forward by the program's moves, making it where it is missing: a `sqlite` store or a `postgres` one; its result is the version that it left and the version that it found, none where it made the store, or the line of the store's refusal, which exits 4 where the store is refused and 7 where it does not answer (versions §3, command line §4 and §5). Settings that `kinegraph serve` or `kinegraph migrate` does not take are the line of their refusal too: `settings_refused`, with the count of the settings that do not pass and as many of them as fit, which exits 6, or the file's, which exits 3 where it is not there, 4 where the system refuses to read it, and 6 where it is not text or not TOML. A refusal of a leaf's own is followed by the leaf's description, then by the program's. `kinegraph describe` is answered from the tree and the names of the six kinds. A fault of the program's own, where a line is not made, is said on standard error, and exits 1.
//!
//! What the program says on standard error is its log (command line §1 item 4, security §4), which `cli_log`'s logger writes, each line at the instant that the system's clock gives: installed first, at `warn`, and set to the level that `--verbose` or `KINEGRAPH_LOG` gives once the words are read, the variable judged before those of command line §6 and refused as `invalid_variable` before `--help` is answered. A fault of the program's own is a line at `error`, and a write of the line or of an event that the system refuses a line at `warn`, each naming the system's error by its kind alone.

#[cfg(test)]
extern crate access as kinegraph_access;
#[cfg(test)]
extern crate deployed_spaces as kinegraph_deployed_spaces;

#[cfg(test)]
#[path = "../../../contexts/access/ports/deployed-spaces/tests/deployed-spaces/answering.rs"]
mod answering;
mod describe;
mod dev;
mod events;
mod leaves;
mod migrate;
mod names;
mod route;
mod serve;
mod space;
#[cfg(test)]
#[path = "../../../formats/access/tests/access/tables.rs"]
mod tables;
#[cfg(test)]
#[path = "../tests/kinegraph/walked.rs"]
mod walked;

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::fmt::Display;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

use cli_client::{Asking, Files, Variables};
use cli_log::{Logger, Verbose};
use cli_runtime::{Asked, Invocation, Place, Printed, Tree};
use output::{
    Asks, Event, Heartbeat, LeafDescription, LeafResult, Line, NextAction, ProgramRefusal, Refused,
};
use runner::Clock;
use runs_clock::SystemClock;
use serde_json::{Map, Value};
use settings::{Given, NotRead, Settings};

use crate::events::Teller;
use crate::leaves::{CONFIG, Leaf};
use crate::migrate::NotMigrated;
use crate::serve::{Listening, Unserved};

#[expect(
    clippy::disallowed_methods,
    reason = "this is the one place that writes the program's output"
)]
fn main() -> ExitCode {
    let now = || SystemClock.now().to_string();
    let installed = cli_log::install(Logger::new(now, std::io::stderr())).ok();
    let words: Vec<OsString> = std::env::args_os().skip(1).collect();
    let mut stdout = std::io::stdout();
    let tree = match leaves::tree() {
        Ok(tree) => tree,
        Err(fault) => return faulted(fault),
    };
    let mut runs = cli_runs::Forms::default();
    let mut forms = |leaf: &LeafDescription, member: &str, value: &str| {
        leaves::form(&mut runs, leaf, member, value)
    };
    let invocation = match cli_runtime::read_judged(&tree, &words, &mut forms) {
        Ok(invocation) => invocation,
        Err(misread) => return printed(misread.line(), &mut stdout),
    };
    let variables: HashMap<OsString, OsString> = std::env::vars_os().collect();
    let verbose = if invocation.verbose() {
        Verbose::Given
    } else {
        Verbose::NotGiven
    };
    let variable = || {
        variables
            .get(OsStr::new(cli_log::VARIABLE))
            .map(OsString::as_os_str)
    };
    match cli_log::level(verbose, variable) {
        Ok(level) => {
            if let Some(installed) = installed {
                installed.set_level(level);
            }
        }
        Err(invalid) => {
            let refusal = ProgramRefusal::InvalidVariable(invalid);
            let line = cli_runtime::variable_line(&tree, &invocation, &refusal);
            return printed(line, &mut stdout);
        }
    }
    let judged = match judged(&tree, &invocation, &variables) {
        Ok(judged) => judged,
        Err(line) => return printed(*line, &mut stdout),
    };
    match invocation.asked() {
        Asked::Run {
            leaf,
            args: Ok(args),
        } => match (Leaf::of(&leaf.leaf().path), judged) {
            (Some(Leaf::Runs(runs)), Some(judged)) => printed(
                cli_client::line(&runs, leaf, args, asking(judged, &variables)),
                &mut stdout,
            ),
            (Some(Leaf::Releases(releases)), Some(judged)) => printed(
                cli_client::line(&releases, leaf, args, asking(judged, &variables)),
                &mut stdout,
            ),
            _ => run(&tree, leaf, args, stdout),
        },
        Asked::Run {
            leaf: _,
            args: Err(misread),
        }
        | Asked::Refused(misread) => printed(misread.line(), &mut stdout),
        Asked::Help(path) => {
            let name = (!path.is_empty()).then(|| path.join(" "));
            described(&tree, name.as_deref(), &mut stdout)
        }
        Asked::Listing(words) => printed(cli_runtime::listing_line(&tree, words), &mut stdout),
        Asked::Version => printed(
            cli_runtime::version_line(env!("CARGO_PKG_VERSION")),
            &mut stdout,
        ),
    }
}

/// Returns what a leaf that asks a server is handed: the variables `judged`, the process's `variables`, the folder in which the program was started and its standard input.
fn asking(judged: Variables, variables: &HashMap<OsString, OsString>) -> Asking<'_> {
    Asking {
        judged,
        variables,
        files: Files {
            folder: &|| std::env::current_dir().ok(),
            input: Some(Box::new(std::io::stdin())),
        },
    }
}

/// Returns the variables of command line §6, judged, where `invocation` runs a leaf of `tree` that asks a server or asks for its help, and none otherwise.
///
/// # Errors
///
/// The line of `invalid_variable`, boxed, of the first variable that is not understood, where the line is made.
fn judged(
    tree: &Tree,
    invocation: &Invocation<'_>,
    variables: &HashMap<OsString, OsString>,
) -> Result<Option<Variables>, Box<Result<Line, output::Unmade>>> {
    let (leaf, args) = match invocation.asked() {
        Asked::Run { leaf, args } => (*leaf, args.as_ref().ok()),
        Asked::Help(path) => match tree.leaf(&path.join(" ")) {
            Some(leaf) => (leaf, None),
            None => return Ok(None),
        },
        Asked::Listing(_) | Asked::Version | Asked::Refused(_) => return Ok(None),
    };
    if matches!(leaf.leaf().asks, Asks::NoServer) {
        return Ok(None);
    }
    Variables::judged(variables, |member| invocation.gives(member))
        .map(Some)
        .map_err(|refusal| {
            let refused = Refused::from(&refusal);
            Box::new(cli_runtime::refused_line(
                leaf,
                args,
                &Place::default(),
                refused,
            ))
        })
}

/// Runs `leaf` of `tree` with `args`, and returns the exit that the program ends with.
fn run(
    tree: &Tree,
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    mut stdout: impl Write + Send + 'static,
) -> ExitCode {
    let options = || {
        (leaves::options())
            .filter_map(|option| {
                let value = args
                    .get(&cli_runtime::member_of(option))
                    .and_then(Value::as_str);
                value.map(|value| (option, value.to_owned()))
            })
            .collect::<Vec<_>>()
    };
    match Leaf::of(&leaf.leaf().path) {
        Some(Leaf::Init) => {
            let line = match cli_init::ran(args, &std::env::current_dir) {
                Ok(written) => cli_runtime::result_line_then(
                    leaf,
                    args,
                    &written.project,
                    written.next_actions,
                )
                .map_err(|unwritten| unwritten.to_string()),
                Err(refusal) => cli_runtime::refusal_line(leaf, args, &refusal)
                    .map_err(|unmade| unmade.to_string()),
            };
            printed(line, &mut stdout)
        }
        Some(Leaf::Convert) => {
            let ran = cli_convert::ran(args, &|| std::env::current_dir().ok());
            printed(converted(leaf, args, ran), &mut stdout)
        }
        Some(Leaf::Graphs(graphs)) => {
            let ran = graphs.ran(args, &|| std::env::current_dir().ok());
            printed(graphed(leaf, args, ran), &mut stdout)
        }
        Some(Leaf::Rehearsals(rehearsals)) => {
            let ran = rehearsals.ran(args, &|| std::env::current_dir().ok());
            let line = match ran {
                Ok(passed) => {
                    cli_runtime::result_line_then(leaf, args, &passed.result, passed.next_actions)
                        .map_err(|unwritten| unwritten.to_string())
                }
                Err(cli_rehearsals::NotTested::Refused(refusal)) => {
                    cli_runtime::refusal_line(leaf, args, &refusal)
                        .map_err(|unmade| unmade.to_string())
                }
                Err(
                    not_tested @ (cli_rehearsals::NotTested::NotCarriedOut { file: _, things: _ }
                    | cli_rehearsals::NotTested::Fault { file: _, fault: _ }),
                ) => return faulted(not_tested),
            };
            printed(line, &mut stdout)
        }
        Some(Leaf::Runs(_) | Leaf::Releases(_)) => {
            faulted("a leaf that asks a server is run with no variable judged")
        }
        Some(Leaf::Describe) => {
            let name = args.get("name").and_then(Value::as_str);
            described(tree, name, &mut stdout)
        }
        Some(Leaf::Dev) => dev::dev(leaf, args, &options(), stdout),
        Some(Leaf::Serve) => serve(leaf, args, &options(), stdout),
        Some(Leaf::Migrate) => migrate(leaf, args, &options(), &mut stdout),
        None => faulted("the tree holds a leaf that the program does not run"),
    }
}

/// Returns the line of what `ran`, `convert`, gave when it ran with `args`: its result with as many items of its two lists as fit, or, where it wrote a file and `--out` names one, the file that holds the result whole; each followed by its next action; or its refusal. A file of `--out` that the system refuses to write is the line of `write_refused`.
fn converted(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    ran: Result<cli_convert::Gave, ProgramRefusal>,
) -> Result<Line, Unlined> {
    let gave = match ran {
        Ok(gave) => gave,
        Err(refusal) => {
            return cli_runtime::refusal_line(leaf, args, &refusal).map_err(Unlined::Unmade);
        }
    };
    let out = args.get("out").and_then(Value::as_str);
    if let Some(named) = out.filter(|_| gave.converted.new.is_some()) {
        return written_out(leaf, args, named, &gave.converted, gave.next_actions);
    }
    let part = |kept| gave.part(kept);
    cli_runtime::parted_line(leaf, args, gave.count(), part, &gave.next_actions)
        .map_err(Unlined::Unwritten)
}

/// Writes `whole`, the whole result that `leaf` gave when it ran with `args`, to the file that `named`, the value of `--out`, names, and returns the line of that file, followed by `next_actions`; or that of `write_refused`, where the system refuses to write it.
fn written_out(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    named: &str,
    whole: &impl LeafResult,
    next_actions: Vec<NextAction>,
) -> Result<Line, Unlined> {
    let whole =
        serde_json::to_value(whole).map_err(|_| Unlined::Unwritten(output::Unwritten::NotJson))?;
    let folder = || std::env::current_dir().ok();
    match cli_client::written_out(Path::new(named), &whole, &folder) {
        Ok(out) => cli_runtime::out_line(leaf, args, &Place::default(), &out, next_actions)
            .map_err(Unlined::Unwritten),
        Err(refusal) => cli_runtime::refusal_line(leaf, args, &refusal).map_err(Unlined::Unmade),
    }
}

/// Returns the line of what `ran`, a leaf of graphs, gave when it ran with `args`: its result, of `kinds list` the page of as many items as fit with its next action, and of `kinds show` the manifest whole, or its cut where it does not fit, or the file of `--out` that holds it; or its refusal. A file of `--out` that the system refuses to write is the line of `write_refused`.
fn graphed(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    ran: Result<cli_graphs::Gave, ProgramRefusal>,
) -> Result<Line, Unlined> {
    let made = match ran {
        Ok(cli_graphs::Gave::Checked(result)) => cli_runtime::result_line(leaf, args, &result),
        Ok(cli_graphs::Gave::Locked(result)) => cli_runtime::result_line(leaf, args, &result),
        Ok(cli_graphs::Gave::Listed(listed)) => {
            cli_runtime::page_line(leaf, args, listed.count(), |kept| listed.page(kept))
        }
        Ok(cli_graphs::Gave::Shown(shown)) => {
            let Some(named) = args.get("out").and_then(Value::as_str) else {
                let cut = || output::ShownKind {
                    manifest: None,
                    ..shown.clone()
                };
                return cli_runtime::kept_line(leaf, args, &shown, cut).map_err(Unlined::Unwritten);
            };
            return written_out(leaf, args, named, &shown, Vec::new());
        }
        Err(refusal) => {
            return cli_runtime::refusal_line(leaf, args, &refusal).map_err(Unlined::Unmade);
        }
    };
    made.map_err(Unlined::Unwritten)
}

/// Why the line of `convert`, or of a leaf of graphs, was not made: each a fault of the program's own.
enum Unlined {
    /// The line of a result was not written.
    Unwritten(output::Unwritten),
    /// The line of a refusal was not made.
    Unmade(output::Unmade),
}

impl Display for Unlined {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unwritten(unwritten) => unwritten.fmt(formatter),
            Self::Unmade(unmade) => unmade.fmt(formatter),
        }
    }
}

/// Prints the line of what `describe` answers for `name`, or of its refusal, and returns the exit that the program ends with.
fn described(tree: &Tree, name: Option<&str>, stdout: &mut impl Write) -> ExitCode {
    let names = names::names(tree, &names::PAGES);
    match cli_runtime::describe(&names, describe::program(), name) {
        Ok(found) => printed(cli_runtime::description_line(tree, name, &found), stdout),
        Err(misread) => printed(misread.line(), stdout),
    }
}

/// Prints `made`, the line where it was made, and returns the exit that the program ends with: the line's, where it was written or the system refused the write, which the log says at `warn` by the kind of the system's error (command line §4); and 1 where the line was not made or not written as JSON, which is a fault of the program.
fn printed(made: Result<Line, impl Display>, stdout: &mut impl Write) -> ExitCode {
    let line = match made {
        Ok(line) => line,
        Err(fault) => return faulted(fault),
    };
    match cli_runtime::print(&line, stdout) {
        Ok(Printed::Written { exit }) => ExitCode::from(exit),
        Ok(Printed::Refused { exit, error }) => {
            log::warn!("the line was not written: {}", cli_log::kind_of(&error));
            ExitCode::from(exit)
        }
        Err(unwritten) => faulted(unwritten),
    }
}

/// Says `fault`, a fault of the program's own, in the log at `error`, and returns the exit 1.
fn faulted(fault: impl Display) -> ExitCode {
    log::error!("{fault}");
    ExitCode::FAILURE
}

/// Starts `leaf`, the server, with `args` and the settings that `options` give, and returns the exit that the program ends with once it stops or does not start: its events where it starts, `ready`, a `heartbeat` after each 15 seconds in which nothing else was written, and `end` once a signal stops it, or once its runner can carry out no command of its runs, with `runner_refused`, which [`Teller`] writes so that none holds the server; the line of its refusal where its settings, its store or the address refuse it; and one line of the log, at `error`, for a failure that no reason names.
fn serve(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    options: &[(&'static str, String)],
    mut stdout: impl Write + Send + 'static,
) -> ExitCode {
    let refused = |refusal: ProgramRefusal| cli_runtime::refusal_line(leaf, args, &refusal);
    let settings = match read(options) {
        Ok(settings) => settings,
        Err(not_read) => return printed(refused(not_read.into()), &mut stdout),
    };
    let started = serve::store(&settings).and_then(|store| Listening::start(&settings, store));
    let listening = match started {
        Ok(listening) => listening,
        Err(Unserved::Refused(refusal)) => return printed(refused(refusal), &mut stdout),
        Err(Unserved::Failed(failed)) => return faulted(failed),
    };
    let stop = match listening.signals() {
        Ok(stop) => stop,
        Err(Unserved::Refused(refusal)) => return printed(refused(refusal), &mut stdout),
        Err(Unserved::Failed(failed)) => return faulted(failed),
    };
    let teller = match Teller::start(stdout) {
        Ok(teller) => teller,
        Err(error) => {
            return faulted(format!("cannot write events: {}", cli_log::kind_of(&error)));
        }
    };
    let warned = |said: &str| log::warn!("{said}");
    teller.first(cli_runtime::ready_event(leaf, listening.readied()));
    let served = listening.serve(
        || {
            let _taken = teller.tell(Event::Heartbeat(Heartbeat { untrusted: false }), warned);
        },
        stop,
    );
    let (end, exit) = serve::end_of(leaf, served);
    match end {
        Ok(end) => teller.end(end, warned),
        Err(unmade) => log::error!("{unmade}"),
    }
    ExitCode::from(exit)
}

/// Moves the store that the settings that `options` give name, as `leaf` with `args`, and returns the exit that the program ends with: the line of its result, or of its refusal; and one line of the log, at `error`, where the system does not give what a connection to a database runs on, which no reason names.
fn migrate(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    options: &[(&'static str, String)],
    stdout: &mut impl Write,
) -> ExitCode {
    let migrated = read(options)
        .map_err(|not_read| NotMigrated::Refused(not_read.into()))
        .and_then(|settings| migrate::migrated(settings.store()));
    match migrated {
        Ok(migrated) => printed(cli_runtime::result_line(leaf, args, &migrated), stdout),
        Err(NotMigrated::Refused(refusal)) => {
            printed(cli_runtime::refusal_line(leaf, args, &refusal), stdout)
        }
        Err(NotMigrated::Unrun(error)) => faulted(format!(
            "cannot reach the store: {}",
            cli_log::kind_of(&error)
        )),
    }
}

/// Returns the server's settings that `options` give, as `serve` and `migrate` read them, through [`read_with`].
fn read(options: &[(&'static str, String)]) -> Result<Settings, NotRead> {
    read_with(options, settings::read)
}

/// Returns what `reading` reads of the settings that `options` give, with the process's variables, a relative path read from the folder that the program was started in, which is asked for only then: `serve`'s settings, which are `migrate`'s too, or `dev`'s, whose reading refuses `production`.
fn read_with(
    options: &[(&'static str, String)],
    reading: impl FnOnce(&Given<'_>) -> Result<Settings, NotRead>,
) -> Result<Settings, NotRead> {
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
    reading(&given)
}
