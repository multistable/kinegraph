// SPDX-License-Identifier: Apache-2.0
//! A leaf that asks a server, as the program runs it: what a host hands the program for it, the leaf's time, what the leaf passes back, the line that the program makes of it, and the faults of the program's own where its line is not made.
//!
//! The program, not the leaf, takes `--server`, `--space` and `--out` out of the leaf's words, makes the leaf's client once, or says the refusal of what it was told, and gives the leaf its client and the caller's files (writing-clis, principle 9). The leaf's work runs on a runtime of its own, one thread's, and ends where the time that its description states is up, whatever call is open (command line §7). The leaf gives back its result whole, the result cut to what fits a line, and its next actions, or what it met; and the program writes the file of `--out`, where the words give one, and makes the line.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fmt;
use std::future::Future;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::time::Duration;

use cli_runtime::Place;
use output::{
    Lasting, LeafDescription, LeafTimedOut, Line, NextAction, ProgramRefusal, Refused, Unmade,
    Unwritten,
};
use serde_json::{Map, Value};

use crate::{Client, Files, Met, Options, Unnamed, Variables, written_out};

/// A leaf that asks a server, which the program runs once it has judged the leaf's words and what it is told.
pub trait Leaf {
    /// Returns what the leaf passes back when it runs with `words`, its arguments but `--server`, `--space` and `--out`, which the program takes, through `client`, with the caller's `files`; or, boxed, what it met.
    fn ran(
        &self,
        words: &Map<String, Value>,
        client: &Client,
        files: &mut Files<'_>,
    ) -> impl Future<Output = Result<Passed, Box<Met>>>;
}

/// What a leaf that asks a server passes back: its result whole, which a file of `--out` holds; the result cut to what fits a line, which stands in its place where the whole would be past the line's bound (command line §10 item 5); and its next actions.
#[derive(Clone, Debug, PartialEq)]
pub struct Passed {
    /// The result, whole.
    pub result: Value,
    /// The result cut to what fits a line.
    pub cut: Value,
    /// The next actions, which the line gives after the result.
    pub next_actions: Vec<NextAction>,
}

/// What a host hands a leaf that asks a server.
pub struct Asking<'a> {
    /// The variables of command line §6, judged before `--help`.
    pub judged: Variables,
    /// The process's variables, which name the certificates that verify an `https://` server.
    pub variables: &'a HashMap<OsString, OsString>,
    /// The caller's side of the files that the leaf reads and writes.
    pub files: Files<'a>,
}

/// A fault of the program's own, where a leaf's line is not made: no reason names it, and the host says it and exits 1.
#[derive(Debug)]
pub enum Fault {
    /// A line is not made.
    Unmade(Unmade),
    /// A result is not written as JSON.
    Unwritten(Unwritten),
    /// The system gives no runtime to run the leaf's work on.
    Runtime(std::io::Error),
    /// A leaf that stays is run as one that finishes.
    Stays,
    /// The leaf met what no reason names.
    Unnamed(Unnamed),
}

impl fmt::Display for Fault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unmade(unmade) => unmade.fmt(formatter),
            Self::Unwritten(unwritten) => unwritten.fmt(formatter),
            Self::Runtime(error) => {
                write!(
                    formatter,
                    "no runtime runs the leaf: {}",
                    cli_log::kind_of(error)
                )
            }
            Self::Stays => formatter.write_str("a leaf that stays is run as one that finishes"),
            Self::Unnamed(unnamed) => unnamed.fmt(formatter),
        }
    }
}

impl std::error::Error for Fault {}

impl From<Unmade> for Fault {
    fn from(unmade: Unmade) -> Self {
        Self::Unmade(unmade)
    }
}

impl From<Unwritten> for Fault {
    fn from(unwritten: Unwritten) -> Self {
        Self::Unwritten(unwritten)
    }
}

/// Returns what `work` gives, run on a runtime of one thread with its sockets and its time, or none where `timeout_seconds` pass first, which ends whatever `work` has open: a call, or a read of a file or of standard input on a thread of its own, which is not waited for.
///
/// # Errors
///
/// [`Fault::Runtime`] where the system gives no runtime.
pub fn within<T>(
    timeout_seconds: NonZeroU32,
    work: impl Future<Output = T>,
) -> Result<Option<T>, Fault> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(Fault::Runtime)?;
    let time = Duration::from_secs(u64::from(timeout_seconds.get()));
    let given = runtime.block_on(async { tokio::time::timeout(time, work).await.ok() });
    // A read of a file or of standard input that does not end holds a thread of the
    // runtime's: the runtime is let go without waiting for it.
    runtime.shutdown_background();
    Ok(given)
}

/// Returns the refusal of a leaf whose time, `timeout_seconds`, was up before it finished.
#[must_use]
pub const fn timed_out(timeout_seconds: NonZeroU32) -> ProgramRefusal {
    ProgramRefusal::LeafTimedOut(LeafTimedOut {
        timeout_seconds: timeout_seconds.get(),
    })
}

/// Returns the line of `leaf`, described by `description`, run with `args`, its arguments as the reader read them, as `asking` gives it to ask: the program takes `--server` and `--space` out of them, tells the client, gives the leaf its client and the files, within its time, and writes the file of `--out` where `args` give one, or passes the result on, whole or cut to what fits a line. A refusal, of what the leaf was told, of its time, of the file, or what the leaf met, is the line of it.
///
/// # Errors
///
/// [`Fault`] where the line is not made, or the leaf stays, which is a fault of the program's; or where the leaf met what no reason names, [`Fault::Unnamed`].
pub fn line(
    leaf: &impl Leaf,
    description: &LeafDescription,
    args: &Map<String, Value>,
    asking: Asking<'_>,
) -> Result<Line, Fault> {
    let refused = |place: &Place, refusal: &ProgramRefusal| {
        cli_runtime::refused_line(description, Some(args), place, Refused::from(refusal))
    };
    let Lasting::Finishes {
        result: _,
        timeout_seconds,
    } = description.leaf().lasting
    else {
        return Err(Fault::Stays);
    };
    let (options, mut words) = match Options::taken(args) {
        Ok(taken) => taken,
        Err(refusal) => return Ok(refused(&Place::default(), &refusal)?),
    };
    let out = (words.remove("out").as_ref())
        .and_then(Value::as_str)
        .map(PathBuf::from);
    let client = match Client::told(asking.judged, options, asking.variables) {
        Ok(client) => client,
        Err(untold) => return Ok(refused(&untold.place, &untold.refusal)?),
    };
    let place = client.place();
    let mut files = asking.files;
    let passed = match within(timeout_seconds, leaf.ran(&words, &client, &mut files))? {
        None => return Ok(refused(place, &timed_out(timeout_seconds))?),
        Some(Err(met)) => {
            let said = match *met {
                Met::Program(refusal) => Refused::from(&refusal),
                Met::Problem(problem) => Refused::from(&problem),
                Met::Unnamed(unnamed) => return Err(Fault::Unnamed(unnamed)),
            };
            return Ok(cli_runtime::refused_line(
                description,
                Some(args),
                place,
                said,
            )?);
        }
        Some(Ok(passed)) => passed,
    };
    let Some(named) = out else {
        let Passed {
            result,
            cut,
            next_actions,
        } = passed;
        let line =
            cli_runtime::passed_line(description, args, place, &result, |_| cut, next_actions);
        return Ok(line);
    };
    match written_out(&named, &passed.result, files.folder) {
        Ok(out) => Ok(cli_runtime::out_line(
            description,
            args,
            place,
            &out,
            passed.next_actions,
        )?),
        Err(refusal) => Ok(refused(place, &refusal)?),
    }
}
