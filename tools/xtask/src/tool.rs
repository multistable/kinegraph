// SPDX-License-Identifier: Apache-2.0
//! Runs a tool, keeps all that it prints, and tells a tool that judged from one that could not.
//!
//! The second is from <https://github.com/multistable/munus> at 5ab447bd31afb14566779abdb615758c324d802e, by The munus Authors.

use std::ffi::OsStr;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::finding::Failure;

/// The folder that holds what each command printed, from the repository's root.
const LOGS: &str = "target/xtask";

/// What a command that was not content printed.
pub(crate) struct Printed {
    /// Its standard output.
    pub(crate) stdout: String,
    /// Its standard error.
    pub(crate) stderr: String,
    /// The failure that it is, unless what it printed names a fault.
    pub(crate) unread: Failure,
}

/// Returns the file that holds all that the command `name` printed, from the root.
pub(crate) fn log(name: &str) -> String {
    format!("{LOGS}/{}.log", name.replace('/', "-"))
}

/// Runs `command` from `root`, with the programs of `path`, no colour, no line broken for its length and no input, and keeps all that it prints in the log of `name`. The program `xtask` is this tool, as it runs now.
///
/// Returns nothing where the tool is content, which its exit alone says, and the failure of one that could not start.
pub(crate) fn run(
    (root, path): (&Path, &OsStr),
    name: &str,
    command: &str,
) -> Result<Option<Printed>, Failure> {
    let mut words = command.split_whitespace();
    let program = words.next().unwrap_or_default();
    let own = std::env::current_exe().ok().filter(|_| program == "xtask");
    let output = Command::new(own.as_deref().unwrap_or(Path::new(program)))
        .args(words)
        .current_dir(root)
        .env("PATH", path)
        .envs([("NO_COLOR", "1"), ("CARGO_TERM_COLOR", "never")])
        .env("COLUMNS", "1000")
        .env_remove("FORCE_COLOR")
        .stdin(Stdio::null())
        .output()
        .map_err(|error| {
            let fix = format!("install `{program}`, and put it on `PATH`");
            Failure::new(program, &format!("it did not start: {error}"), &fix)
        })?;
    let [stdout, stderr] =
        [output.stdout, output.stderr].map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
    let log = log(name);
    let all = format!("$ {command}\n{stdout}\n{stderr}\n{}\n", output.status);
    let kept = fs::create_dir_all(root.join(LOGS)).and_then(|()| fs::write(root.join(&log), all));
    kept.map_err(|error| {
        let fix = format!("make `{LOGS}` a folder that can be written to");
        Failure::new(
            "xtask",
            &format!("`{log}` cannot be written: {error}"),
            &fix,
        )
    })?;
    if output.status.success() {
        return Ok(None);
    }
    let mut lines = stdout.lines().chain(stderr.lines());
    let last = lines
        .rfind(|line| !line.trim().is_empty())
        .unwrap_or_default();
    let ended = format!(
        "`{command}` ended with {}, and named no fault that can be read",
        output.status
    );
    let unread = Failure::new(
        program,
        &format!("{ended}. Its last line: {last}"),
        &format!("read `{log}`, which holds all that it printed, and correct what stops it"),
    );
    Ok(Some(Printed {
        stdout,
        stderr,
        unread,
    }))
}

/// Does `work` for each of `all`, all at once, and returns what each came to, in their order.
pub(crate) fn at_once<T: Sync, R: Send>(all: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    std::thread::scope(|threads| {
        let work = &work;
        let run = |one| threads.spawn(move || work(one));
        let running: Vec<_> = all.iter().map(run).collect();
        let ended = running.into_iter().map(std::thread::ScopedJoinHandle::join);
        ended
            .map(|one| one.unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
            .collect()
    })
}
