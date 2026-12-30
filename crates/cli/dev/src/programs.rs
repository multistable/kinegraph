// SPDX-License-Identifier: Apache-2.0
//! The workers' programs that `dev` starts to work (project §5): started, heard, and ended.
//!
//! Each is started as the project file gives it (project §2), in the order of its list, with no shell, in the project's folder, standard input closed, and in a group of programs of its own. It is told its server and its space as a worker is told them (worker §5), `KINEGRAPH_SERVER` the address at which `dev`'s server listens and `KINEGRAPH_SPACE` `dev`, and the variables that [`Developing`](crate::Developing) holds, by which it is told the runner that `dev` serves; neither `KINEGRAPH_CREDENTIAL` nor `KINEGRAPH_CREDENTIAL_FILE` reaches it, and every other variable does, as `dev` has it. A program that the system cannot start is no refusal: it is told as `worker`, with no status, and the kind of the system's error is for `dev`'s log.
//!
//! Each of its two streams is read a line at a time, and only while `dev` has room for the line's event, so that a program which writes faster than `dev`'s events are taken waits on its own stream, and nothing that `dev` holds grows.
//!
//! The worker's command is the program, and nothing that it started outlives it. `dev` ends a program by asking its group to end, `SIGTERM`, and ends the group outright, `SIGKILL`, where it is still there [`GRACE`] later. What is left of a group once its program has ended is ended in the same way: `dev` asks it to end as the program is heard as ended, where it had not asked already, and ends it outright where it is still there [`GRACE`] after it asked. The group's streams are read until it is through, so that a line which what is left of it writes as it ends is told as any line is. A program that ends while `dev` has not asked it to is told as `worker`, with its status where it has one, after every line that it wrote: once its streams have closed, or its group is through.
//!
//! A group's number is the system's to give again once the group is empty, so `dev` signals it at three moments alone, and keeps it no longer: as its program is heard as ended, while the number is held by what is left of the group or has been freed that instant; at the end of the grace, where a signal of none finds the group there; and as `dev` lets go of a program before it is through with its group. A group whose program has ended and whose two streams have closed is asked whether it is there, and is through where it is not. The grace's end is the last moment that `dev` holds a group's number: between the program's end and it, another program takes the number only where the system has given every other number of its range within the grace. A program that `dev` lets go of, by any road, an unwind among them, before it is through with its group has what is left of the group ended outright at once: its end not taken, its program holds the number; its end taken, `dev` is within the grace.

use std::ffi::OsString;
use std::future::Future;
use std::io;
use std::num::NonZeroU32;
use std::os::unix::process::CommandExt as _;
use std::pin::Pin;
use std::process::{ExitStatus, Stdio};
use std::task::{Context, Poll};
use std::time::Duration;

use cli_project::{Project, program};
use exchange::{CREDENTIAL_FILE_VARIABLE, CREDENTIAL_VARIABLE, SERVER_VARIABLE, SPACE_VARIABLE};
use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;
use output::SaidStream;
use tokio::process::{ChildStderr, ChildStdout, Command};
use tokio::time::{Sleep, sleep};

use crate::lines::{Line, Lines};

/// How long `dev` waits for a program that it asked to end before it ends it outright (project §5).
pub(crate) const GRACE: Duration = Duration::from_secs(10);

/// The space that `dev` deploys to, and that its workers work in (project §5): the space of development, of which the examples of a leaf that asks a server ask too.
pub(crate) const SPACE: &str = cli_client::DEVELOPMENT_SPACE;

/// What a program, once it is begun, ends as.
type Exit = Pin<Box<dyn Future<Output = io::Result<ExitStatus>>>>;

/// A worker's program that `dev` started.
struct Running {
    /// Its place in the list of the project file, counted from 1.
    worker: NonZeroU32,
    /// Its group of programs, which it leads.
    group: Pid,
    /// What it ends as.
    exit: Exit,
    /// Its status, once it has ended.
    ended: Option<Status>,
    /// Its standard output's lines, until they end.
    out: Option<Lines<ChildStdout>>,
    /// Its standard error's lines, until they end.
    err: Option<Lines<ChildStderr>>,
    /// Where its group was asked to end, by `dev` or as the program ended: when the group is ended outright, where it is still there.
    asked: Option<Pin<Box<Sleep>>>,
    /// Whether `dev` asked the program to end before it ended, so that its end is not told.
    wanted: bool,
    /// Whether `dev` is through with its group: ended outright, or found no longer there; its number is signalled no more.
    through: bool,
    /// Whether its end has been given back, or, where `dev` asked it to end, passed over.
    told: bool,
}

/// The status that a program ended with, where it has one: none where a signal ended it.
#[derive(Clone, Copy, Debug)]
struct Status(Option<u32>);

/// Whether `dev` has room for the event of a program's line: where its queue of events is empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Room {
    /// It has.
    Free,
    /// It has not.
    Full,
}

/// What `dev` heard of its programs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Heard {
    /// A program wrote a line.
    Said {
        /// The program's place in the list of the project file.
        worker: NonZeroU32,
        /// The stream that it wrote on.
        stream: SaidStream,
        /// The line.
        line: Line,
    },
    /// A program ended that `dev` did not ask to end, with its status where it has one.
    Ended {
        /// The program's place in the list of the project file.
        worker: NonZeroU32,
        /// Its status.
        status: Option<u32>,
    },
}

/// A program that the system could not start.
#[derive(Debug)]
pub(crate) struct NotStarted {
    /// The program's place in the list of the project file.
    pub(crate) worker: NonZeroU32,
    /// The kind of the system's error, as [`cli_log::kind_of`] says it.
    pub(crate) said: &'static str,
}

/// The workers' programs that run.
#[derive(Default)]
pub(crate) struct Programs {
    /// The variables that each is told beside its server and its space, by their names.
    variables: Vec<(&'static str, OsString)>,
    /// Each that runs, or has ended and whose streams are still read.
    running: Vec<Running>,
}

impl Programs {
    /// Returns the programs of a `dev` that tells each of them `variables` beside its server and its space, none of which runs.
    pub(crate) const fn telling(variables: Vec<(&'static str, OsString)>) -> Self {
        Self {
            variables,
            running: Vec::new(),
        }
    }

    /// Starts each worker's program of `project`, in the order of its list, told `url`, the address at which `dev`'s server listens, and the variables that `dev` tells each; returns those that the system could not start.
    pub(crate) fn start(&mut self, project: &Project, url: &str) -> Vec<NotStarted> {
        let mut not_started = Vec::new();
        for (place, worker) in (1_u32..).zip(&project.workers) {
            let Some(worker_place) = NonZeroU32::new(place) else {
                continue;
            };
            let command = worker.command();
            match started(
                worker_place,
                &project.folder,
                &command,
                url,
                &self.variables,
            ) {
                Ok(running) => self.running.push(running),
                Err(said) => not_started.push(NotStarted {
                    worker: worker_place,
                    said: cli_log::kind_of(&said),
                }),
            }
        }
        not_started
    }

    /// Returns how many programs run.
    pub(crate) fn count(&self) -> usize {
        self.running.len()
    }

    /// Returns whether every program has ended with its group, whatever its streams still hold.
    pub(crate) fn all_ended(&self) -> bool {
        (self.running.iter()).all(|running| running.ended.is_some() && running.through)
    }

    /// Drops every program that has ended, with what its streams still hold.
    pub(crate) fn drop_ended(&mut self) {
        self.running.retain(|running| running.ended.is_none());
    }

    /// Asks each program that runs, and that `dev` has not asked already, to end: its group is sent `SIGTERM`, and `SIGKILL` `grace` later where it is still there.
    pub(crate) fn end(&mut self, grace: Duration) {
        for running in &mut self.running {
            if running.asked.is_none() && running.ended.is_none() {
                running.wanted = true;
                running.ask(grace);
            }
        }
    }

    /// Returns what the programs said or did, where one did; a line is read only where `room` says that `dev` has room for its event. A program that `dev` asked to end is dropped once it has ended and its streams have given what they held, with no word of its end.
    pub(crate) fn poll_heard(&mut self, context: &mut Context<'_>, room: Room) -> Poll<Heard> {
        let mut index = 0;
        while let Some(running) = self.running.get_mut(index) {
            if let Some(heard) = running.poll(context, room) {
                if running.done() {
                    self.running.remove(index);
                }
                return Poll::Ready(heard);
            }
            if running.done() {
                self.running.remove(index);
                continue;
            }
            index += 1;
        }
        Poll::Pending
    }
}

impl Running {
    /// Asks the program's group to end, and begins its grace.
    fn ask(&mut self, grace: Duration) {
        signalled(self.group, Signal::SIGTERM);
        self.asked = Some(Box::pin(sleep(grace)));
    }

    /// Returns what the program said or did, where it did, reading a line only where `room` says so. As the program is heard as ended, what is left of its group is asked to end, where `dev` had not asked already; at the end of the grace, the group is ended outright where it is still there. The streams are read until the group is through; once the program has ended and its streams have closed, or its group is through, its end is given back, but where `dev` asked it to end.
    fn poll(&mut self, context: &mut Context<'_>, room: Room) -> Option<Heard> {
        if self.ended.is_none()
            && let Poll::Ready(status) = self.exit.as_mut().poll(context)
        {
            let status = status.ok().and_then(|status| status.code());
            self.ended = Some(Status(status.map(i32::cast_unsigned)));
            if self.asked.is_none() {
                self.ask(GRACE);
            }
        }
        if !self.through
            && let Some(asked) = self.asked.as_mut()
            && asked.as_mut().poll(context).is_ready()
        {
            if there(self.group) {
                signalled(self.group, Signal::SIGKILL);
            }
            self.through = true;
        }
        if room == Room::Full {
            return None;
        }
        if let Some(heard) = self.said(context) {
            return Some(heard);
        }
        let Status(status) = self.ended?;
        let closed = self.out.is_none() && self.err.is_none();
        if !self.through && closed && !there(self.group) {
            self.through = true;
        }
        if self.told || !(closed || self.through) {
            return None;
        }
        self.told = true;
        (!self.wanted).then_some(Heard::Ended {
            worker: self.worker,
            status,
        })
    }

    /// Returns the next line that one of the program's streams gives, where one has come; a stream at its end is read no more.
    fn said(&mut self, context: &mut Context<'_>) -> Option<Heard> {
        let worker = self.worker;
        let streams: [(&mut dyn PollLine, SaidStream); 2] = [
            (&mut self.out, SaidStream::Out),
            (&mut self.err, SaidStream::Err),
        ];
        for (lines, stream) in streams {
            if let Poll::Ready(line) = lines.poll_next(context) {
                match line {
                    Some(line) => {
                        return Some(Heard::Said {
                            worker,
                            stream,
                            line,
                        });
                    }
                    None => lines.close(),
                }
            }
        }
        None
    }

    /// Returns whether `dev` is through with the program: it has ended, its end was given back or passed over, and its group is through.
    fn done(&self) -> bool {
        self.told && self.through
    }
}

/// A stream's lines, while they are read.
trait PollLine {
    /// Returns the next line, or none at the stream's end; pending where no line has come, or the stream is read no more.
    fn poll_next(&mut self, context: &mut Context<'_>) -> Poll<Option<Line>>;
    /// Reads the stream no more.
    fn close(&mut self);
}

impl<R: tokio::io::AsyncRead + Unpin> PollLine for Option<Lines<R>> {
    fn poll_next(&mut self, context: &mut Context<'_>) -> Poll<Option<Line>> {
        self.as_mut()
            .map_or(Poll::Pending, |lines| lines.poll_line(context))
    }

    fn close(&mut self) {
        *self = None;
    }
}

/// Returns the program of `command`, the worker's at the place `worker`, started in `folder` in a group of its own and told `url` and `variables`, with its streams read; or what the system said where it could not start it.
fn started(
    worker: NonZeroU32,
    folder: &std::path::Path,
    command: &[String],
    url: &str,
    variables: &[(&'static str, OsString)],
) -> io::Result<Running> {
    let no_word = || io::Error::new(io::ErrorKind::InvalidInput, "the command holds no word");
    let mut std = program(folder, command, &[]).ok_or_else(no_word)?;
    std.process_group(0)
        .envs(variables.iter().map(|(name, value)| (name, value)))
        .env(SERVER_VARIABLE, url)
        .env(SPACE_VARIABLE, SPACE)
        .env_remove(CREDENTIAL_VARIABLE)
        .env_remove(CREDENTIAL_FILE_VARIABLE)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = Command::from(std).kill_on_drop(true).spawn()?;
    let group = (child.id())
        .and_then(|id| i32::try_from(id).ok())
        .map(Pid::from_raw)
        .ok_or_else(|| io::Error::other("the system gave the program no id"))?;
    let out = child.stdout.take().map(Lines::new);
    let err = child.stderr.take().map(Lines::new);
    Ok(Running {
        worker,
        group,
        exit: Box::pin(async move { child.wait().await }),
        ended: None,
        out,
        err,
        asked: None,
        wanted: false,
        through: false,
        told: false,
    })
}

/// Sends `signal` to the group of programs `group`; a group that has ended already takes none.
fn signalled(group: Pid, signal: Signal) {
    // A group whose programs have all ended is no longer there to be signalled.
    let _ = killpg(group, signal);
}

/// A program that `dev` lets go of before it is through with its group, by any road, an unwind among them, has what is left of its group ended outright, so that no program of it outlives `dev`.
impl Drop for Running {
    fn drop(&mut self) {
        if !self.through {
            signalled(self.group, Signal::SIGKILL);
        }
    }
}

/// Returns whether the group of programs `group` is there, as a signal of none finds it.
fn there(group: Pid) -> bool {
    killpg(group, None).is_ok()
}

#[cfg(test)]
mod tests;
