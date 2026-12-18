// SPDX-License-Identifier: Apache-2.0
//! Runs a tool for no longer than its limit, keeps all that it prints, and tells a tool that judged from one that could not.
//!
//! The second is from <https://github.com/multistable/munus> at 5ab447bd31afb14566779abdb615758c324d802e, by The munus Authors.

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use nix::errno::Errno;
use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;

use crate::finding::Failure;

/// The folder that holds what each command printed, from the repository's root.
const LOGS: &str = "target/xtask";

/// How a command that started came to its end.
pub(crate) enum Ran {
    /// It was content, which its exit alone says.
    Content,
    /// It was not content, and printed this.
    Printed(Printed),
    /// It ran for its limit, in seconds, and was stopped. The last lines that it printed.
    Stopped(u64, String),
}

/// How many lines of each stream a stopped command shows.
const LAST: usize = 3;

/// How many characters of each line a stopped command shows.
const WIDE: usize = 200;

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

/// Runs `command` from `root`, with the programs of `path`, no colour, no line broken for its length and no input, for `limit` seconds at most, and keeps all that it prints in the log of `name`. The program `xtask` is `own`, the file that this tool was started from.
///
/// Returns how it came to its end, and the failure of one that could not start.
pub(crate) fn run(
    (root, path, own): (&Path, &OsStr, &Path),
    name: &str,
    command: &str,
    limit: Option<u64>,
) -> Result<Ran, Failure> {
    let mut words = command.split_whitespace();
    let program = words.next().unwrap_or_default();
    let own = (program == "xtask").then_some(own);
    let mut tool = Command::new(own.unwrap_or(Path::new(program)));
    tool.args(words)
        .current_dir(root)
        .env("PATH", path)
        .envs([("NO_COLOR", "1"), ("CARGO_TERM_COLOR", "never")])
        .env("COLUMNS", "1000")
        .env_remove("FORCE_COLOR")
        .stdin(Stdio::null());
    let log = log(name);
    let streams = ["out", "err"].map(|stream| root.join(&log).with_extension(stream));
    let status = ended(&mut tool, &streams, limit, (program, &log));
    let [stdout, stderr] = streams.map(|stream| {
        let bytes = fs::read(&stream).unwrap_or_default();
        let _ = fs::remove_file(stream);
        String::from_utf8_lossy(&bytes).into_owned()
    });
    let status = status?;
    let end = status.map_or_else(
        || "stopped at its limit".to_owned(),
        |status| status.to_string(),
    );
    let all = format!("$ {command}\n{stdout}\n{stderr}\n{end}\n");
    let kept = fs::create_dir_all(root.join(LOGS)).and_then(|()| fs::write(root.join(&log), all));
    kept.map_err(|error| {
        let fix = format!("make `{LOGS}` a folder that can be written to");
        Failure::new(
            "xtask",
            &format!("`{log}` cannot be written: {error}"),
            &fix,
        )
    })?;
    let Some(status) = status else {
        // Cargo prints its report as JSON, and what a person reads beside it.
        let last = |text: &str| {
            let read = |line: &&str| !line.trim().is_empty() && !line.starts_with('{');
            let mut lines: Vec<String> = text
                .lines()
                .filter(read)
                .map(|line| line.chars().take(WIDE).collect())
                .collect();
            lines.drain(..lines.len().saturating_sub(LAST));
            lines.join(" / ")
        };
        let lasts = [last(&stdout), last(&stderr)];
        let last: Vec<&String> = lasts.iter().filter(|last| !last.is_empty()).collect();
        let last = last
            .iter()
            .map(|last| last.as_str())
            .collect::<Vec<_>>()
            .join(" | ");
        return Ok(Ran::Stopped(limit.unwrap_or_default(), last));
    };
    if status.success() {
        return Ok(Ran::Content);
    }
    let mut lines = stdout.lines().chain(stderr.lines());
    let last = lines
        .rfind(|line| !line.trim().is_empty())
        .unwrap_or_default();
    let ended = format!("`{command}` ended with {status}, and named no fault that can be read");
    let unread = Failure::new(
        program,
        &format!("{ended}. Its last line: {last}"),
        &format!("read `{log}`, which holds all that it printed, and correct what stops it"),
    );
    Ok(Ran::Printed(Printed {
        stdout,
        stderr,
        unread,
    }))
}

/// Starts `tool`, the program `program`, as the first of a process group of its own, and waits for it to end for `limit` seconds at most. Returns how it ended, or nothing where it ran for its limit, and then the whole group is ended, since a tool starts others.
///
/// Each stream goes to its file, and no pipe: a program that outlives the tool would hold a pipe open, and its end would be waited for without end.
fn ended(
    tool: &mut Command,
    [out, err]: &[PathBuf; 2],
    limit: Option<u64>,
    (program, log): (&str, &str),
) -> Result<Option<ExitStatus>, Failure> {
    let unkept = |error: io::Error| {
        let fix = format!("make `{LOGS}` a folder that can be written to");
        Failure::new(
            "xtask",
            &format!("`{log}` cannot be written: {error}"),
            &fix,
        )
    };
    let kept = |stream: &PathBuf| {
        let made = stream.parent().map_or(Ok(()), fs::create_dir_all);
        made.and_then(|()| File::create(stream)).map_err(unkept)
    };
    let tool = tool.stdout(kept(out)?).stderr(kept(err)?).process_group(0);
    let mut child = tool.spawn().map_err(|error| {
        let fix = format!("install `{program}`, and put it on `PATH`");
        Failure::new(program, &format!("it did not start: {error}"), &fix)
    })?;
    let lost = |error: &dyn std::fmt::Display| {
        let fix = format!("read `{log}`, and end what is left of it by hand");
        Failure::new(
            program,
            &format!("it could not be waited for, or stopped: {error}"),
            &fix,
        )
    };
    let Some(limit) = limit else {
        return child.wait().map(Some).map_err(|error| lost(&error));
    };
    let group = Pid::from_raw(i32::try_from(child.id()).map_err(|error| lost(&error))?);
    let (end, wait) = mpsc::channel();
    std::thread::spawn(move || end.send(child.wait()));
    if let Ok(status) = wait.recv_timeout(Duration::from_secs(limit)) {
        return status.map(Some).map_err(|error| lost(&error));
    }
    // The group may have ended in the instant after the limit, and then there is none to signal.
    match killpg(group, Signal::SIGKILL) {
        Ok(()) | Err(Errno::ESRCH) => {}
        Err(error) => return Err(lost(&error)),
    }
    let status = wait.recv().map_err(|error| lost(&error))?;
    status.map(|_| None).map_err(|error| lost(&error))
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
