// SPDX-License-Identifier: Apache-2.0
//! The workers' programs that `dev` starts to work (project §5): started, heard, and ended.
//!
//! Each is started as the project file gives it (project §2), in the order of its list, with no shell, in the project's folder, standard input closed, and in a group of programs of its own. It is told its server and its space as a worker is told them (worker §5), `KINEGRAPH_SERVER` the address at which `dev`'s server listens and `KINEGRAPH_SPACE` `dev`; neither `KINEGRAPH_CREDENTIAL` nor `KINEGRAPH_CREDENTIAL_FILE` reaches it, and every other variable does, as `dev` has it. A program that the system cannot start is no refusal: it is told as `worker`, with no status, and what the system said is for `dev`'s log.
//!
//! Each of its two streams is read a line at a time, and only while `dev` has room for the line's event, so that a program which writes faster than `dev`'s events are taken waits on its own stream, and nothing that `dev` holds grows. Once the program has ended, what its streams hold already is read, and they are read no more, since a program that it started may hold them open.
//!
//! `dev` ends a program by asking its group to end, `SIGTERM`, and ends the group outright, `SIGKILL`, where the program has not ended [`GRACE`] later, so that a program which the worker's command started ends with it. A program that ends while `dev` has not asked it to is told as `worker`, with its status where it has one.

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

/// The space that `dev` deploys to, and that its workers work in (project §5).
pub(crate) const SPACE: &str = "dev";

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
    /// Where `dev` has asked it to end: when it ends it outright, where it has not ended.
    asked: Option<Pin<Box<Sleep>>>,
    /// Whether it has been ended outright.
    killed: bool,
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
    /// What the system said.
    pub(crate) said: String,
}

/// The workers' programs that run.
#[derive(Default)]
pub(crate) struct Programs {
    /// Each that runs, or has ended and whose streams are still read.
    running: Vec<Running>,
}

impl Programs {
    /// Starts each worker's program of `project`, in the order of its list, told `url`, the address at which `dev`'s server listens; returns those that the system could not start.
    pub(crate) fn start(&mut self, project: &Project, url: &str) -> Vec<NotStarted> {
        let mut not_started = Vec::new();
        for (place, worker) in (1_u32..).zip(&project.workers) {
            let Some(worker_place) = NonZeroU32::new(place) else {
                continue;
            };
            match started(&project.folder, &worker.command(), url) {
                Ok(running) => self.running.push(Running {
                    worker: worker_place,
                    ..running
                }),
                Err(said) => not_started.push(NotStarted {
                    worker: worker_place,
                    said: said.to_string(),
                }),
            }
        }
        not_started
    }

    /// Returns how many programs run.
    pub(crate) fn count(&self) -> usize {
        self.running.len()
    }

    /// Returns whether every program has ended, whatever its streams still hold.
    pub(crate) fn all_ended(&self) -> bool {
        self.running.iter().all(|running| running.ended.is_some())
    }

    /// Drops every program that has ended, with what its streams still hold.
    pub(crate) fn drop_ended(&mut self) {
        self.running.retain(|running| running.ended.is_none());
    }

    /// Asks each program that runs, and that `dev` has not asked already, to end: its group is sent `SIGTERM`, and `SIGKILL` [`GRACE`] later where it has not ended.
    pub(crate) fn end(&mut self, grace: Duration) {
        for running in &mut self.running {
            if running.asked.is_none() && running.ended.is_none() {
                signalled(running.group, Signal::SIGTERM);
                running.asked = Some(Box::pin(sleep(grace)));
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
    /// Returns what the program said or did, where it did, reading a line only where `room` says so; ends it outright where `dev` asked it to end and it has not by then. Once it has ended, its streams are read until they give no more at once, and then its end is given back, but where `dev` asked it to end.
    fn poll(&mut self, context: &mut Context<'_>, room: Room) -> Option<Heard> {
        if self.ended.is_none()
            && let Poll::Ready(status) = self.exit.as_mut().poll(context)
        {
            let status = status.ok().and_then(|status| status.code());
            self.ended = Some(Status(status.map(i32::cast_unsigned)));
        }
        if self.ended.is_none()
            && !self.killed
            && let Some(asked) = self.asked.as_mut()
            && asked.as_mut().poll(context).is_ready()
        {
            signalled(self.group, Signal::SIGKILL);
            self.killed = true;
        }
        if room == Room::Full {
            return None;
        }
        if let Some(heard) = self.said(context) {
            return Some(heard);
        }
        let Status(status) = self.ended?;
        self.out = None;
        self.err = None;
        if self.told {
            return None;
        }
        self.told = true;
        self.asked.is_none().then_some(Heard::Ended {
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

    /// Returns whether `dev` is through with the program: it has ended, its streams are read no more, and its end was given back or passed over.
    fn done(&self) -> bool {
        self.told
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

/// Returns the program of `command`, started in `folder` in a group of its own and told `url`, with its streams read, at its place 1 until its caller gives its own; or what the system said where it could not start it.
fn started(folder: &std::path::Path, command: &[String], url: &str) -> io::Result<Running> {
    let no_word = || io::Error::new(io::ErrorKind::InvalidInput, "the command holds no word");
    let mut std = program(folder, command, &[]).ok_or_else(no_word)?;
    std.process_group(0)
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
        worker: NonZeroU32::MIN,
        group,
        exit: Box::pin(async move { child.wait().await }),
        ended: None,
        out,
        err,
        asked: None,
        killed: false,
        told: false,
    })
}

/// Sends `signal` to the group of programs `group`; a group that has ended already takes none.
fn signalled(group: Pid, signal: Signal) {
    // A group whose programs have all ended is no longer there to be signalled.
    let _ = killpg(group, signal);
}

#[cfg(test)]
mod tests {
    use std::future::poll_fn;
    use std::num::NonZeroU32;
    use std::path::PathBuf;
    use std::task::Poll;
    use std::time::Duration;

    use cli_project::Project;
    use nix::sys::signal::kill;
    use nix::unistd::Pid;
    use output::SaidStream;
    use tokio::time::{sleep, timeout};

    use super::{GRACE, Heard, Programs, Room};
    use crate::lines::Line;

    /// How long a test waits for what a program does before it fails.
    const PATIENCE: Duration = Duration::from_secs(30);

    /// Returns the project of a folder of the test `name`'s own, whose workers' programs are the shell scripts `scripts`, in their order.
    fn project(name: &str, scripts: &[&str]) -> Project {
        let folder: PathBuf = [
            env!("CARGO_MANIFEST_DIR"),
            "..",
            "..",
            "..",
            "target",
            "tmp",
        ]
        .iter()
        .collect::<PathBuf>()
        .join(format!("kinegraph-cli-dev-{name}"));
        if folder.exists() {
            std::fs::remove_dir_all(&folder).unwrap();
        }
        std::fs::create_dir_all(&folder).unwrap();
        let mut text = "project = 1\n".to_owned();
        for (at, script) in scripts.iter().enumerate() {
            let file = folder.join(format!("{at}.sh"));
            std::fs::write(&file, script).unwrap();
            let command = serde_json::json!(["/bin/sh", file]);
            text = format!("{text}\n[[workers]]\ncommand = {command}\n");
        }
        std::fs::write(folder.join("kinegraph.toml"), text).unwrap();
        cli_project::project(&std::fs::canonicalize(&folder).unwrap()).unwrap()
    }

    /// Returns a runtime of the program's kind: one thread, with its time and its processes.
    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
    }

    /// Returns the next thing that `programs` heard, with room for every line.
    async fn next(programs: &mut Programs) -> Heard {
        let heard = poll_fn(|context| programs.poll_heard(context, Room::Free));
        timeout(PATIENCE, heard).await.unwrap()
    }

    /// Returns a line of `text`, whole.
    fn line(text: &str) -> Line {
        Line {
            bytes: text.as_bytes().to_vec(),
            past: false,
        }
    }

    /// A program that ends by itself is heard: each line that it wrote, on either stream, the last with no line feed among them, and then its end, with its status.
    ///
    /// Scenario: a worker's program writes `a` and a line feed on its standard output, `b` with none on its standard error, and ends with status 4.
    ///
    /// Expected behavior:
    /// - the first two things heard, in either order, are `b` on `err` and `a` on `out`, of worker 1;
    /// - the third is the end of worker 1, with status 4, and the program is dropped.
    #[test]
    fn a_program_that_ends_by_itself_is_heard_after_its_lines() {
        let project = project("ends", &["printf 'a\\n'; printf 'b' >&2; exit 4\n"]);
        let worker = NonZeroU32::MIN;

        let (mut heard, count) = runtime().block_on(async {
            let mut programs = Programs::default();
            assert!(programs.start(&project, "http://127.0.0.1:1").is_empty());
            let mut heard = vec![next(&mut programs).await, next(&mut programs).await];
            heard.sort_by_key(|heard| format!("{heard:?}"));
            heard.push(next(&mut programs).await);
            (heard, programs.count())
        });

        let ended = heard.pop();
        assert_eq!(
            heard,
            [
                Heard::Said {
                    worker,
                    stream: SaidStream::Err,
                    line: line("b")
                },
                Heard::Said {
                    worker,
                    stream: SaidStream::Out,
                    line: line("a")
                },
            ]
        );
        assert_eq!(
            ended,
            Some(Heard::Ended {
                worker,
                status: Some(4)
            })
        );
        assert_eq!(count, 0);
    }

    /// `dev` asks a program's group to end, and ends the group outright where the program has not ended within its grace: a program that the worker's command started ends with it, and an end that `dev` asked for is not heard.
    ///
    /// Scenario: a worker's program that takes no `SIGTERM` starts a wait of its own, which takes none either, and writes its number; `dev` asks the programs to end, with a grace of 200 milliseconds.
    ///
    /// Expected behavior:
    /// - the program is dropped, with nothing heard of its end;
    /// - the wait that it started is no longer there.
    #[test]
    fn a_program_that_does_not_end_is_ended_outright_with_its_group() {
        let project = project(
            "outright",
            &["trap '' TERM\n/bin/sleep 600 &\necho $!\nwait\n"],
        );

        let (waiting, count) = runtime().block_on(async {
            let mut programs = Programs::default();
            assert!(programs.start(&project, "http://127.0.0.1:1").is_empty());
            let Heard::Said {
                line,
                worker: _,
                stream: _,
            } = next(&mut programs).await
            else {
                panic!("the program wrote no number");
            };
            let waiting = Pid::from_raw(String::from_utf8(line.bytes).unwrap().parse().unwrap());
            programs.end(Duration::from_millis(200));
            let dropped = poll_fn(|context| match programs.poll_heard(context, Room::Free) {
                Poll::Ready(heard) => panic!("heard {heard:?}"),
                Poll::Pending if programs.count() == 0 => Poll::Ready(()),
                Poll::Pending => Poll::Pending,
            });
            timeout(PATIENCE, dropped).await.unwrap();
            let gone = async {
                while kill(waiting, None).is_ok() {
                    sleep(Duration::from_millis(10)).await;
                }
            };
            timeout(PATIENCE, gone).await.unwrap();
            (waiting, programs.count())
        });

        assert_eq!(count, 0);
        assert!(kill(waiting, None).is_err());
    }

    /// A program that the system cannot start is given back with its place, and the others start.
    ///
    /// Scenario: a project's first worker's program is a file that is not there, and its second a shell script that ends at once.
    ///
    /// Expected behavior:
    /// - one program is given back as not started, worker 1, with what the system said;
    /// - one program runs.
    #[test]
    fn a_program_that_the_system_cannot_start_is_given_back() {
        let mut project = project("not-started", &["exit 0\n"]);
        let missing = cli_project::Worker {
            program: "/no/such/program".to_owned(),
            arguments: Vec::new(),
        };
        project.workers.insert(0, missing);

        let (not_started, count) = runtime().block_on(async {
            let mut programs = Programs::default();
            let not_started = programs.start(&project, "http://127.0.0.1:1");
            (not_started, programs.count())
        });

        assert_eq!(not_started.len(), 1);
        assert_eq!(not_started[0].worker, NonZeroU32::MIN);
        assert_ne!(not_started[0].said, "");
        assert_eq!(count, 1);
    }

    /// `dev` waits 10 seconds for a program that it asked to end before it ends it outright (project §5).
    ///
    /// Scenario: the grace is read.
    ///
    /// Expected behavior:
    /// - it is 10 seconds.
    #[test]
    fn the_grace_is_ten_seconds() {
        assert_eq!(GRACE, Duration::from_secs(10));
    }
}
