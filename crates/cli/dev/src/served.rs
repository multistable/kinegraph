// SPDX-License-Identifier: Apache-2.0
//! `dev` once its server listens: its first pass of the four, then a pass after each change, until it is told to end, its folder is no longer there, or its server ends by itself (project §5).
//!
//! It runs as one task on its program's runtime, which awaits everything that it waits on at once: being told to end, its server's end, the hand-off of its next event to the writer, the watcher's word, each worker's program and its lines, the step of the pass that it is at, and the heartbeat. Its events wait in one queue, and the next is handed to the writer once the one before is taken, on a thread of the runtime's pool, so that `dev` goes on while the writer is held; a program's line is read only while the queue is empty, so that what `dev` holds stays bounded. `heartbeat` is written after each [`HEARTBEAT`] in which nothing else was handed over, once `ready` is.
//!
//! As it ends, it gives up the step that it is at: a program that it asked for its manifests is ended outright, and a call in flight is dropped. It then ends the workers' programs, as after a change, stops its server and waits for its end, and hands over what its queue still holds, for no longer than [`ENDING`], so that a writer that is held does not hold the exit.

use std::collections::VecDeque;
use std::future::{Future, poll_fn};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use cli_client::{Client, Met};
use cli_graphs::Made;
use cli_project::Patience;
use output::{Event, LeafDescription, NoFile, ProblemRead, ProgramRefusal};
use serde_json::{Map, Value};
use tokio::task::{JoinHandle, spawn_blocking};
use tokio::time::{Instant, Sleep, sleep};

use crate::events::Making;
use crate::programs::{GRACE, Heard, Programs, Room, SPACE};
use crate::record::{Gone, Kept, Record, record};
use crate::watched::Watched;

/// How long `dev` writes nothing before it writes `heartbeat` (command line §1).
pub(crate) const HEARTBEAT: Duration = Duration::from_secs(15);

/// How long `dev`, as it ends, waits for the writer to take what its queue still holds.
const ENDING: Duration = Duration::from_secs(1);

/// How `dev` is told to end, as `serve` is: at once, as `SIGINT` asks, or draining, as `SIGTERM` asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    /// At once.
    Now,
    /// Draining.
    Draining,
}

/// The server that `dev` started, as its program runs it.
pub trait Server {
    /// Asks the server to stop, as `told` says.
    fn stop(&mut self, told: Told);

    /// Returns how the server ended, once it has: well, or with `runner_refused` where its runner's serving ended by itself.
    fn poll_ended(&mut self, context: &mut Context<'_>) -> Poll<Result<(), ProgramRefusal>>;
}

/// Where `dev`'s events and its log go, as its program writes them.
pub trait Tell {
    /// Returns what hands `event` to the writer of the events, waiting until it takes it, which `dev` runs on a thread of the runtime's pool; it gives whether the writer took it.
    fn handing(&mut self, event: Event) -> Box<dyn FnOnce() -> bool + Send>;

    /// Says `said` in `dev`'s log, at `warn`.
    fn warn(&mut self, said: &str);
}

/// A refusal by which `dev` does not begin: the program's own, or a server's problem.
#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    /// The program's own.
    Program(ProgramRefusal),
    /// The problem of the server that `dev` started.
    Problem(ProblemRead),
}

/// How `dev` ended.
#[derive(Clone, Debug, PartialEq)]
pub enum Ended {
    /// It was told to end before it began: it writes no event, and its exit is 0.
    Quiet,
    /// It did not begin: the line of the refusal, and nothing else.
    NotBegun(Refusal),
    /// What no reason names, said on standard error, with the exit 1.
    Failed(String),
    /// It began and ended, well or with the refusal that its `end` holds.
    End(Result<(), ProgramRefusal>),
}

/// What `dev` is given once its server listens.
pub struct Developing<'d, S, T> {
    /// `dev`'s description.
    pub description: &'d LeafDescription,
    /// The arguments that it was given.
    pub args: &'d Map<String, Value>,
    /// The project's folder, as the system resolves it.
    pub folder: PathBuf,
    /// The watcher of the folder, made before the store.
    pub watched: Watched,
    /// The server that it started.
    pub server: S,
    /// The address at which the server listens, as `ready` holds it.
    pub url: String,
    /// The file of the server's store, where it keeps one.
    pub store: Option<PathBuf>,
    /// Where its events and its log go.
    pub tell: &'d mut T,
    /// What says that it is told to end, and how.
    pub told: Pin<Box<dyn Future<Output = Told> + 'd>>,
}

/// What a call of `dev`'s server gives.
pub(crate) type Call = Pin<Box<dyn Future<Output = Result<Map<String, Value>, Box<Met>>>>>;

/// The step of a pass that `dev` is at.
pub(crate) enum Step {
    /// None: it waits for a change.
    Idle,
    /// The first: the making of the lock file.
    Making {
        /// The making, on a thread of the runtime's pool.
        work: JoinHandle<Result<Made, ProgramRefusal>>,
        /// The time that its programs share, which `dev` gives up as it ends.
        patience: Arc<Patience>,
        /// Which making of the pass it is.
        again: Again,
    },
    /// The second: the check.
    Checking {
        /// The check, on a thread of the runtime's pool.
        work: JoinHandle<Result<cli_graphs::CheckedFolder, ProgramRefusal>>,
    },
    /// The plan of the third.
    Planning {
        /// The call of `plan`.
        call: Call,
    },
    /// The end of the programs that ran, before the third.
    Ending,
    /// The third.
    Deploying {
        /// The call of `deploy`.
        call: Call,
    },
}

/// Which making of a pass a making is: its first, or the making once more after a change that came during the first, which alone counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Again {
    /// The first.
    First,
    /// The making once more.
    Once,
}

/// What a pass carries from one step to the next.
#[derive(Default)]
pub(crate) struct Pass {
    /// Whether it is the first, before `ready`.
    pub(crate) first: bool,
    /// Whether it does all four.
    pub(crate) all: bool,
    /// What its making gave.
    pub(crate) made: Option<Made>,
    /// The body of its deployment.
    pub(crate) body: Option<Map<String, Value>>,
    /// The workflow of the folder's first document that a run is started of by name alone.
    pub(crate) started: Option<String>,
    /// Whether it ended the programs that ran.
    pub(crate) ended: bool,
}

/// How `dev` ends: what it ends with, and where it is in ending.
struct Finishing {
    /// What it ends with.
    finish: Ended,
    /// How its server is asked to stop.
    told: Told,
    /// Whether the server was asked to stop.
    stopped: bool,
    /// The making that it gave up, which ends the program that it runs: waited for, so that no such program outlives `dev`.
    making: Option<JoinHandle<Result<Made, ProgramRefusal>>>,
    /// Once the programs have ended, until when it waits for the writer to take what they wrote and what the queue holds.
    flushing: Option<Pin<Box<Sleep>>>,
}

/// `dev`, once its server listens.
pub(crate) struct Dev<'d, S, T> {
    /// What makes its events.
    pub(crate) making: Making<'d>,
    /// The project's folder.
    pub(crate) folder: PathBuf,
    /// What every look at the folder leaves out of `dev`'s store.
    pub(crate) kept: Kept,
    /// The address at which its server listens.
    pub(crate) url: String,
    /// The client of its server.
    pub(crate) client: Rc<Client>,
    /// Where its events and its log go.
    pub(crate) tell: &'d mut T,
    /// Its server.
    server: S,
    /// How its server ended, once it has.
    server_ended: Option<Result<(), ProgramRefusal>>,
    /// What says that it is told to end, until it is.
    told: Option<Pin<Box<dyn Future<Output = Told> + 'd>>>,
    /// The watcher of the folder.
    watched: Watched,
    /// Whether word came, or a pass ended, since `dev` last judged how the files stand.
    pub(crate) woken: bool,
    /// How the files stood when `dev` began its latest making, or its latest check where it made none.
    pub(crate) baseline: Record,
    /// The workers' programs that run.
    pub(crate) programs: Programs,
    /// The lock file beside which `dev` last started the workers' programs.
    pub(crate) started_lock: Option<cli_graphs::Locked>,
    /// Whether `dev` has answered a change to a file that is no document since it last started them.
    pub(crate) answered_other: bool,
    /// Whether `ready` was handed over.
    pub(crate) begun: bool,
    /// The step that it is at.
    pub(crate) step: Step,
    /// What the pass carries.
    pub(crate) pass: Pass,
    /// The events that wait to be handed over.
    queue: VecDeque<Event>,
    /// The hand-off of the event before, where the writer has not taken it.
    handing: Option<JoinHandle<bool>>,
    /// When `heartbeat` is written, where nothing else is first.
    beat: Pin<Box<Sleep>>,
    /// How it ends, once it ends.
    finishing: Option<Finishing>,
}

/// Returns how `dev` ended, given `developing`, once its server listens: it makes its first pass of the four, writes `ready`, and answers each change until it is told to end, its folder is no longer there, or its server ends by itself.
pub async fn served<S: Server, T: Tell>(developing: Developing<'_, S, T>) -> Ended {
    let Developing {
        description,
        args,
        folder,
        watched,
        server,
        url,
        store,
        tell,
        told,
    } = developing;
    let client = SPACE
        .parse()
        .map_err(|_| "the space `dev` is no space's name".to_owned())
        .and_then(|space| Client::own(&url, space).map_err(|_| format!("no client of {url}")));
    let client = match client {
        Ok(client) => Rc::new(client),
        Err(failed) => return Ended::Failed(failed),
    };
    let mut dev = Dev {
        making: Making { description, args },
        kept: Kept::of(store.as_deref()),
        folder,
        url,
        client,
        tell,
        server,
        server_ended: None,
        told: Some(told),
        watched,
        woken: false,
        baseline: Record::default(),
        programs: Programs::default(),
        started_lock: None,
        answered_other: false,
        begun: false,
        step: Step::Idle,
        pass: Pass::default(),
        queue: VecDeque::new(),
        handing: None,
        beat: Box::pin(sleep(HEARTBEAT)),
        finishing: None,
    };
    dev.begin();
    poll_fn(|context| dev.poll(context)).await
}

impl<S: Server, T: Tell> Dev<'_, S, T> {
    /// Returns how `dev` ended, once it has; and otherwise awaits each thing that it waits on, and does what came, until nothing more has.
    fn poll(&mut self, context: &mut Context<'_>) -> Poll<Ended> {
        loop {
            let mut moved = self.poll_told(context);
            moved |= self.poll_server(context);
            moved |= self.poll_handing(context);
            moved |= self.poll_watched(context);
            moved |= self.poll_programs(context);
            moved |= self.finishing.is_none() && self.poll_step(context);
            moved |= self.poll_beat(context);
            if let Some(ended) = self.poll_finishing(context) {
                return Poll::Ready(ended);
            }
            if !moved {
                return Poll::Pending;
            }
        }
    }

    /// Puts `event` in the queue of those that wait to be handed over.
    pub(crate) fn tell(&mut self, event: Event) {
        self.queue.push_back(event);
    }

    /// Ends as `told` asks, where it is told to end.
    fn poll_told(&mut self, context: &mut Context<'_>) -> bool {
        let Some(told) = self.told.as_mut() else {
            return false;
        };
        let Poll::Ready(told) = told.as_mut().poll(context) else {
            return false;
        };
        self.told = None;
        let finish = if self.begun {
            Ended::End(Ok(()))
        } else {
            Ended::Quiet
        };
        self.finish(finish, told);
        true
    }

    /// Ends with how the server ended, where it ended by itself.
    fn poll_server(&mut self, context: &mut Context<'_>) -> bool {
        if self.server_ended.is_some() {
            return false;
        }
        let Poll::Ready(ended) = self.server.poll_ended(context) else {
            return false;
        };
        self.server_ended = Some(ended.clone());
        let finish = match ended {
            ended if self.begun => Ended::End(ended),
            Ok(()) => Ended::Quiet,
            Err(refusal) => Ended::NotBegun(Refusal::Program(refusal)),
        };
        self.finish(finish, Told::Now);
        true
    }

    /// Hands the next event to the writer, once it has taken the one before.
    fn poll_handing(&mut self, context: &mut Context<'_>) -> bool {
        if let Some(handing) = self.handing.as_mut() {
            if Pin::new(handing).poll(context).is_pending() {
                return false;
            }
            self.handing = None;
            self.beat.as_mut().reset(Instant::now() + HEARTBEAT);
            return true;
        }
        let Some(event) = self.queue.pop_front() else {
            return false;
        };
        self.handing = Some(spawn_blocking(self.tell.handing(event)));
        true
    }

    /// Takes the watcher's word, saying its errors in `dev`'s log.
    fn poll_watched(&mut self, context: &mut Context<'_>) -> bool {
        let Poll::Ready(woken) = self.watched.poll_woken(context) else {
            return false;
        };
        for error in woken.errors {
            self.tell.warn(&format!(
                "the watcher of the project's folder said: {error}"
            ));
        }
        self.woken = true;
        true
    }

    /// Puts what the workers' programs said or did in the queue, a line only where the queue is empty.
    fn poll_programs(&mut self, context: &mut Context<'_>) -> bool {
        let room = if self.queue.is_empty() {
            Room::Free
        } else {
            Room::Full
        };
        let Poll::Ready(heard) = self.programs.poll_heard(context, room) else {
            return false;
        };
        let event = match heard {
            Heard::Said {
                worker,
                stream,
                line,
            } => self.making.said(worker, stream, &line),
            Heard::Ended { worker, status } => self.making.worker(worker, status),
        };
        self.tell(event);
        true
    }

    /// Writes `heartbeat` where nothing else was handed over for [`HEARTBEAT`], once `ready` was.
    fn poll_beat(&mut self, context: &mut Context<'_>) -> bool {
        if self.beat.as_mut().poll(context).is_pending() {
            return false;
        }
        self.beat.as_mut().reset(Instant::now() + HEARTBEAT);
        if self.begun && self.queue.is_empty() && self.handing.is_none() {
            let heartbeat = self.making.heartbeat();
            self.tell(heartbeat);
        }
        true
    }

    /// Begins to end with `finish`, its server to be stopped as `told` asks, where it is not ending already: gives up the step that it is at, stops watching, and asks the workers' programs to end.
    pub(crate) fn finish(&mut self, finish: Ended, told: Told) {
        if self.finishing.is_some() {
            return;
        }
        let making = match std::mem::replace(&mut self.step, Step::Idle) {
            Step::Making {
                work,
                patience,
                again: _,
            } => {
                patience.give_up();
                Some(work)
            }
            Step::Idle
            | Step::Checking { work: _ }
            | Step::Planning { call: _ }
            | Step::Ending
            | Step::Deploying { call: _ } => None,
        };
        self.watched.stop();
        self.programs.end(GRACE);
        self.finishing = Some(Finishing {
            finish,
            told,
            stopped: false,
            making,
            flushing: None,
        });
    }

    /// Returns how `dev` ended, once the making that it gave up, its programs and its server have ended and the writer has taken what the programs wrote and what the queue holds, or [`ENDING`] has passed since the programs ended; or, before it began, once its server has ended.
    fn poll_finishing(&mut self, context: &mut Context<'_>) -> Option<Ended> {
        let finishing = self.finishing.as_mut()?;
        if let Some(making) = finishing.making.as_mut() {
            if Pin::new(making).poll(context).is_pending() {
                return None;
            }
            finishing.making = None;
        }
        if self.programs.count() > 0 {
            if !self.programs.all_ended() {
                return None;
            }
            let lines = finishing
                .flushing
                .get_or_insert_with(|| Box::pin(sleep(ENDING)));
            if lines.as_mut().poll(context).is_pending() {
                return None;
            }
            self.programs.drop_ended();
        }
        if !finishing.stopped {
            finishing.stopped = true;
            if self.server_ended.is_none() {
                self.server.stop(finishing.told);
            }
        }
        self.server_ended.as_ref()?;
        if !self.begun {
            return Some(finishing.finish.clone());
        }
        let flushing = finishing
            .flushing
            .get_or_insert_with(|| Box::pin(sleep(ENDING)));
        let flushed = self.queue.is_empty() && self.handing.is_none();
        (flushed || flushing.as_mut().poll(context).is_ready()).then(|| finishing.finish.clone())
    }

    /// Ends as it does when it is told to, with `no_file` of the folder, which is no longer there; or, before it began, is refused so.
    pub(crate) fn gone(&mut self) {
        let refusal = ProgramRefusal::NoFile(NoFile {
            path: cli_runtime::cut_path(&self.folder),
        });
        let finish = if self.begun {
            Ended::End(Err(refusal))
        } else {
            Ended::NotBegun(Refusal::Program(refusal))
        };
        self.finish(finish, Told::Draining);
    }

    /// Returns how the files under the folder stand; or ends, where the folder is no longer there.
    pub(crate) fn looked(&mut self) -> Option<Record> {
        record(&self.folder, &self.kept)
            .map_err(|Gone| self.gone())
            .ok()
    }

    /// Returns the project's folder.
    pub(crate) fn folder(&self) -> &Path {
        &self.folder
    }
}
