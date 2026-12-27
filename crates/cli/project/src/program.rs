// SPDX-License-Identifier: Apache-2.0
//! A worker's program, started, timed, ended and heard (project §2, §4).
//!
//! The program is started with no shell, in the project's folder, with standard input closed and the environment as it is: the system finds it by its first word, as it finds any program, and a first word that holds a path separator and is not absolute is read from the project's folder. Each of its two streams is read on a thread of its own, which hands what it reads to one channel; standard output is kept as far as the bound that the leaf gives and one byte more, so that what went past the bound is told by its length, and what comes after is read and not kept; standard error is kept by the [`Said`] keeper. A leaf that takes a lock file gives [`OUT_BYTES`].
//!
//! A [`Patience`] is the time that the programs a leaf starts share, counted from the first one's start, by a thread that waits for it on a channel of its own and tells the program that is running when it is up. Once both streams have closed, the program is asked whether it has ended at each short receive of the channel, until it has or the time is up; so no clock is read and nothing sleeps. The leaf waits for both streams to close for as long as the time lasts. When the time is up, the program is asked whether it has ended: where it has, while a program that it started itself holds its streams open, it is heard as ended, with its status and what was read of it by then, and those streams are left to their readers, which are not waited for; where it has not, it is ended outright, as the system ends one (`SIGKILL`, where the system has it), and has given nothing. What it started itself is not reached.

use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf, is_separator};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::Duration;

use crate::Said;
use crate::said::Keeper;

/// How long the leaf waits on the channel between two questions of whether a program whose streams have closed has ended.
const ASKED_AGAIN: Duration = Duration::from_millis(10);

/// The most bytes of what a worker's program writes on standard output that `kinds lock` takes: as many as a body of `deploy` may hold (API §1, project §4).
pub const OUT_BYTES: usize = 16_777_216;

/// How many bytes a stream's reader reads at once.
const READ_BYTES: usize = 8192;

/// What a program gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    /// The system could not start it.
    NotStarted,
    /// It had not ended when the time was up, and was ended; or the time was up before it was started, and it was not.
    TimeUp {
        /// What it wrote on standard error before it was ended.
        said: Said,
    },
    /// It ended.
    Ended(Ended),
}

/// A program that ended, and what it wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ended {
    /// Whether it ended with the status 0.
    pub succeeded: bool,
    /// The status that it ended with, where it has one: none where a signal ended it. The system's 32 bits are read as a whole number from 0.
    pub status: Option<u32>,
    /// What it wrote on standard output, as far as the bound that the leaf gave and one byte more: longer than the bound where it wrote past it.
    pub out: Vec<u8>,
    /// What it wrote on standard error.
    pub said: Said,
}

/// The time that the programs a leaf starts share, counted from the first one's start.
pub struct Patience {
    /// The time.
    time: Duration,
    /// Whether the time is up, and the channel of the program that is running.
    told: Arc<Mutex<Told>>,
    /// The channel that ends the thread that waits for the time, once the patience is dropped; given once that thread is started, at the first program's start.
    waited: OnceLock<Sender<()>>,
}

/// What the thread that waits for the time tells.
#[derive(Default)]
struct Told {
    /// Whether the time is up.
    up: bool,
    /// The channel of the program that is running, where one is.
    running: Option<Sender<Event>>,
}

/// What the leaf hears of a program.
enum Event {
    /// Bytes that it wrote on standard output.
    Out(Vec<u8>),
    /// Bytes that it wrote on standard error.
    Err(Vec<u8>),
    /// One of its streams closed.
    Closed,
    /// The time is up.
    Up,
}

impl Patience {
    /// Returns the patience of `time`, which no program has begun to count.
    #[must_use]
    pub fn new(time: Duration) -> Self {
        Self {
            time,
            told: Arc::new(Mutex::new(Told::default())),
            waited: OnceLock::new(),
        }
    }

    /// Begins to count the time where no program has, and makes `to` the channel that is told when it is up; or returns false where it is already up.
    fn running(&self, to: Sender<Event>) -> bool {
        self.waited.get_or_init(|| {
            let (end, ended) = mpsc::channel::<()>();
            let (time, told) = (self.time, Arc::clone(&self.told));
            thread::spawn(move || waited(&ended, time, &told));
            end
        });
        let mut told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        if told.up {
            return false;
        }
        told.running = Some(to);
        true
    }

    /// Ends the program that is running outright, as when the time is up, and starts none more: what a leaf that is told to end asks. It is heard as having not ended in its time.
    pub fn give_up(&self) {
        up(&self.told);
    }

    /// Tells nothing more to the program that was running.
    fn ended(&self) {
        let mut told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        told.running = None;
    }
}

/// Waits `time` on `ended`, and then, where the patience is not dropped, marks the time up and tells the program that is running.
fn waited(ended: &Receiver<()>, time: Duration, told: &Mutex<Told>) {
    if !matches!(ended.recv_timeout(time), Err(RecvTimeoutError::Timeout)) {
        return;
    }
    up(told);
}

/// Marks the time up, and tells the program that is running.
fn up(told: &Mutex<Told>) {
    let mut told = told.lock().unwrap_or_else(PoisonError::into_inner);
    told.up = true;
    if let Some(running) = &told.running {
        // A program that has just ended no longer listens.
        let _ = running.send(Event::Up);
    }
}

/// Returns what the program that `command` starts, in the project's folder `folder`, with `added` after its words, gave within `patience`, of its standard output as far as `bound` bytes and one more.
#[must_use]
pub fn heard(
    folder: &Path,
    command: &[String],
    added: &[&str],
    patience: &Patience,
    bound: usize,
) -> Heard {
    let (to, from) = mpsc::channel();
    if !patience.running(to.clone()) {
        return Heard::TimeUp {
            said: Said::default(),
        };
    }
    let heard = started(folder, command, added).map_or(Heard::NotStarted, |child| {
        listened(child, &to, &from, bound)
    });
    patience.ended();
    heard
}

/// Returns the program that `command`, with `added` after its words, starts in `folder`; none where the system does not start it, or `command` is empty.
fn started(folder: &Path, command: &[String], added: &[&str]) -> Option<Child> {
    program(folder, command, added)?
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()
}

/// Returns what starts the program of `command`, with `added` after its words, in the project's folder `folder`: with no shell, standard input closed and the environment as it is, the system finding it by its first word, and a first word that holds a path separator and is not absolute read from `folder`; none where `command` is empty. The leaf that starts it says what becomes of its two streams.
#[must_use]
pub fn program(folder: &Path, command: &[String], added: &[&str]) -> Option<Command> {
    let (first, rest) = command.split_first()?;
    let program = PathBuf::from(first);
    let program = if first.chars().any(is_separator) && !program.is_absolute() {
        folder.join(program)
    } else {
        program
    };
    let mut started = Command::new(program);
    started
        .args(rest)
        .args(added)
        .current_dir(folder)
        .stdin(Stdio::null());
    Some(started)
}

/// Returns what `child` gave, heard on `from`, to which its streams' readers and the patience send by `to`, of its standard output as far as `bound` bytes and one more.
fn listened(mut child: Child, to: &Sender<Event>, from: &Receiver<Event>, bound: usize) -> Heard {
    let mut open = 0_u8;
    if let Some(out) = child.stdout.take() {
        read(out, to.clone(), Event::Out);
        open += 1;
    }
    if let Some(err) = child.stderr.take() {
        read(err, to.clone(), Event::Err);
        open += 1;
    }
    let (mut out, mut said) = (Vec::new(), Keeper::default());
    loop {
        let event = if open > 0 {
            from.recv().ok()
        } else {
            match child.try_wait() {
                Ok(Some(status)) => return Heard::Ended(ended(status, out, said.said())),
                Ok(None) => match from.recv_timeout(ASKED_AGAIN) {
                    Ok(event) => Some(event),
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(RecvTimeoutError::Disconnected) => None,
                },
                Err(_) => None,
            }
        };
        match event {
            Some(Event::Out(bytes)) => {
                let room = bound.saturating_add(1).saturating_sub(out.len());
                out.extend(bytes.iter().take(room));
            }
            Some(Event::Err(bytes)) => said.heard(&bytes),
            Some(Event::Closed) => open = open.saturating_sub(1),
            Some(Event::Up) => {
                if let Ok(Some(status)) = child.try_wait() {
                    return Heard::Ended(ended(status, out, said.said()));
                }
                end(&mut child);
                return Heard::TimeUp { said: said.said() };
            }
            None => {
                end(&mut child);
                let said = said.said();
                return Heard::Ended(Ended {
                    succeeded: false,
                    status: None,
                    out,
                    said,
                });
            }
        }
    }
}

/// Ends `child` outright, and waits for the system to say that it has ended, which it says at once.
fn end(child: &mut Child) {
    // A program that has ended by itself cannot be ended, and its end is what is waited for.
    let _ = child.kill();
    let _ = child.wait();
}

/// Returns the end of a program that ended with `status`, having written `out` and `said`.
fn ended(status: ExitStatus, out: Vec<u8>, said: Said) -> Ended {
    Ended {
        succeeded: status.success(),
        status: status.code().map(i32::cast_unsigned),
        out,
        said,
    }
}

/// Reads `stream` on a thread of its own, sending to `to` each part that it reads, as `event` holds it, and then that it closed; a part that the system refuses to read closes it.
fn read(mut stream: impl Read + Send + 'static, to: Sender<Event>, event: fn(Vec<u8>) -> Event) {
    thread::spawn(move || {
        let mut buffer = [0_u8; READ_BYTES];
        loop {
            match stream.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => {
                    let part = buffer.get(..read).unwrap_or_default().to_vec();
                    if to.send(event(part)).is_err() {
                        return;
                    }
                }
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        // The leaf no longer listens where it has ended the program.
        let _ = to.send(Event::Closed);
    });
}
