// SPDX-License-Identifier: Apache-2.0
//! `kinegraph dev`, as the program runs it (project §5): its settings, its folder, its watcher, its server, and its events and log.
//!
//! It resolves its folder, through `cli_dev`, then reads `dev`'s settings, which refuse `production` and, where none names the store's file, keep it in the project's folder, then reads the folder, before it makes anything; then it makes the watcher of the folder, and only then the store, so that a watcher that cannot be made leaves nothing behind: that is said in the log at `error`, by the kind of the system's error, and exits 1, since no reason names it. The server is made and served as `serve`'s is, on a thread of its own, which stops it when `dev` asks; `dev` runs on the program's thread, on a runtime of its own, which takes `SIGINT`, `SIGHUP` and `SIGTERM` before the server listens. `dev`'s events are written by [`Teller`], which is started with the first, so that a refusal by which `dev` does not begin is the line of that refusal alone. Its log is the program's (security §4): a fault of the program's own at `error`, and a write that the system refuses at `warn`, each error that the system gave by its kind alone.

use std::future::Future as _;
use std::io::Write;
use std::pin::Pin;
use std::process::ExitCode;
use std::sync::mpsc::{SyncSender, channel};
use std::task::{Context, Poll};

use cli_dev::{Developing, Ended, Refusal, Server, Tell, Told};
use listen::Stop;
use output::{Event, LeafDescription, ProgramRefusal};
use serde_json::{Map, Value};
use settings::{Settings, Store};
use tokio::signal::unix::{Signal, SignalKind, signal};
use tokio::sync::oneshot;

use crate::events::Teller;
use crate::serve::{self, Listening, SERVING_ON, Unserved};
use crate::{faulted, printed, read_with};

/// The server that `dev` started, on a thread of its own.
struct Served {
    /// What asks it to stop, until `dev` has.
    stop: Option<oneshot::Sender<Stop>>,
    /// What says how it ended.
    ended: oneshot::Receiver<Result<(), ProgramRefusal>>,
}

impl Server for Served {
    fn stop(&mut self, told: Told) {
        let stop = match told {
            Told::Now => Stop::Now,
            Told::Draining => Stop::Draining(SERVING_ON),
        };
        if let Some(asks) = self.stop.take() {
            // A server that has ended takes no stop.
            let _taken = asks.send(stop);
        }
    }

    fn poll_ended(&mut self, context: &mut Context<'_>) -> Poll<Result<(), ProgramRefusal>> {
        // A server whose thread ended with no word ended as one that stopped.
        Pin::new(&mut self.ended)
            .poll(context)
            .map(|ended| ended.unwrap_or(Ok(())))
    }
}

/// Where `dev`'s events go: the writer of its events, started with the first.
struct Telling<W> {
    /// Standard output, until the writer is started.
    out: Option<W>,
    /// The writer, once it is started.
    teller: Option<Teller>,
    /// What hands the writer an event, until `dev` has ended.
    sender: Option<SyncSender<Event>>,
}

/// Says in the log, at `warn`, what the writer of the events said went wrong.
fn warned(said: &str) {
    log::warn!("{said}");
}

impl<W: Write + Send + 'static> Tell for Telling<W> {
    fn handing(&mut self, event: Event) -> Box<dyn FnOnce() -> bool + Send> {
        if let Some(out) = self.out.take() {
            match Teller::start(out) {
                Ok(teller) => {
                    self.sender = Some(teller.sender());
                    self.teller = Some(teller);
                }
                Err(error) => log::error!("cannot write events: {}", cli_log::kind_of(&error)),
            }
        }
        if let Some(teller) = &self.teller {
            teller.say(warned);
        }
        match self.sender.clone() {
            Some(sender) => Box::new(move || sender.send(event).is_ok()),
            None => Box::new(|| false),
        }
    }
}

/// How `dev`'s server came to listen, or did not.
enum Begun<T> {
    /// It listens, as `T` says.
    Listening(T),
    /// Its store or its address refused it.
    Refused(ProgramRefusal),
    /// It failed as no reason names.
    Failed(String),
}

/// Starts `leaf`, `dev`, with `args` and the settings that `options` give, and returns the exit that the program ends with once it ends or does not begin: its events where it begins, the line of its refusal where it does not, and one line of the log, at `error`, for a failure that no reason names.
pub(crate) fn dev(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    options: &[(&'static str, String)],
    mut stdout: impl Write + Send + 'static,
) -> ExitCode {
    let refused = |refusal: ProgramRefusal| cli_runtime::refusal_line(leaf, args, &refusal);
    let folder = cli_dev::folder(args, &|| std::env::current_dir().ok());
    let settings = match &folder {
        Ok(project) => read_with(options, |given| settings::read_in_project(given, project)),
        // A folder that `dev` refuses is said once its settings are read, so that a refusal of
        // theirs comes first; with no project's folder, their default is read as every path is.
        Err(_) => read_with(options, settings::read_in_development),
    };
    let settings = match settings {
        Ok(settings) => settings,
        Err(not_read) => return printed(refused(not_read.into()), &mut stdout),
    };
    let read = match folder.and_then(cli_dev::read) {
        Ok(read) => read,
        Err(refusal) => return printed(refused(refusal), &mut stdout),
    };
    let watched = match cli_dev::watched(&read.folder) {
        Ok(watched) => watched,
        Err(error) => {
            let kind = cli_dev::kind(&error);
            return faulted(format!("cannot watch the project's folder: {kind}"));
        }
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    let runtime = match runtime {
        Ok(runtime) => runtime,
        Err(error) => return faulted(format!("cannot run: {}", cli_log::kind_of(&error))),
    };
    let (mut interrupt, mut hangup, mut terminate) = match signals(&runtime) {
        Ok(signals) => signals,
        Err(error) => {
            return faulted(format!("cannot take signals: {}", cli_log::kind_of(&error)));
        }
    };
    let store = match settings.store() {
        Store::Sqlite { data } => Some(data.clone()),
        Store::Memory => None,
    };
    let (served, url) = match started(settings) {
        Begun::Listening(url) => url,
        Begun::Refused(refusal) => return printed(refused(refusal), &mut stdout),
        Begun::Failed(failed) => return faulted(failed),
    };
    let told = std::future::poll_fn(move |context| {
        if interrupt.poll_recv(context).is_ready() || hangup.poll_recv(context).is_ready() {
            Poll::Ready(Told::Now)
        } else if terminate.poll_recv(context).is_ready() {
            Poll::Ready(Told::Draining)
        } else {
            Poll::Pending
        }
    });
    let mut telling = Telling {
        out: Some(stdout),
        teller: None,
        sender: None,
    };
    let developing = Developing {
        description: leaf,
        args,
        folder: read.folder,
        watched,
        server: served,
        url,
        store,
        tell: &mut telling,
        told: Box::pin(told),
    };
    let ended = runtime.block_on(cli_dev::served(developing));
    runtime.shutdown_background();
    let Telling {
        out,
        teller,
        sender,
    } = telling;
    drop(sender);
    ended_as(leaf, args, ended, out, teller)
}

/// Returns the signals that `dev` takes on `runtime`: `SIGINT`, `SIGHUP` and `SIGTERM`. A hangup is taken as an interrupt is: the workers' programs stand in groups of their own, which the terminal's hangup does not reach (project §5).
fn signals(runtime: &tokio::runtime::Runtime) -> std::io::Result<(Signal, Signal, Signal)> {
    let _entered = runtime.enter();
    Ok((
        signal(SignalKind::interrupt())?,
        signal(SignalKind::hangup())?,
        signal(SignalKind::terminate())?,
    ))
}

/// Returns the exit that `dev` ends with, once it has ended as `ended`: its `end`, which `teller` writes; the line of the refusal by which it did not begin, on `out`; nothing, where it was told to end before it began; or one line of the log, at `error`.
fn ended_as<W: Write + Send + 'static>(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    ended: Ended,
    out: Option<W>,
    teller: Option<Teller>,
) -> ExitCode {
    match ended {
        Ended::Quiet => ExitCode::SUCCESS,
        Ended::Failed(failed) => faulted(failed),
        Ended::NotBegun(refusal) => {
            let line = match refusal {
                Refusal::Program(refusal) => cli_runtime::refusal_line(leaf, args, &refusal),
                Refusal::Problem(problem) => cli_runtime::refused_line(
                    leaf,
                    Some(args),
                    &cli_runtime::Place::default(),
                    output::Refused::from(&problem),
                ),
            };
            match out {
                Some(mut out) => printed(line, &mut out),
                None => faulted("dev did not begin once its events were written"),
            }
        }
        Ended::End(served) => {
            let (end, exit) = serve::end_of(leaf, served);
            match (end, teller) {
                (Ok(end), Some(teller)) => teller.end(end, warned),
                (Ok(_), None) => {}
                (Err(unmade), _) => log::error!("{unmade}"),
            }
            ExitCode::from(exit)
        }
    }
}

/// Makes the store that `settings` name and listens where they say, as `serve` does, on a thread of its own, which then serves until it is asked to stop or its runner's serving ends by itself; returns the server, with the address at which it listens, or why it does not.
fn started(settings: Settings) -> Begun<(Served, String)> {
    let (begun, listened) = channel::<Begun<String>>();
    let (stop, stopped) = oneshot::channel();
    let (end, ended) = oneshot::channel();
    let thread = std::thread::Builder::new()
        .name("server".to_owned())
        .spawn(move || {
            let store = match serve::store(&settings) {
                Ok(store) => store,
                Err(refusal) => return drop(begun.send(Begun::Refused(refusal))),
            };
            let listening = match Listening::start(&settings, store) {
                Ok(listening) => listening,
                Err(Unserved::Listen(refusal)) => return drop(begun.send(Begun::Refused(refusal))),
                Err(Unserved::Failed(failed)) => {
                    return drop(begun.send(Begun::Failed(failed.to_string())));
                }
            };
            if begun.send(Begun::Listening(listening.url())).is_err() {
                return;
            }
            let asked = async { stopped.await.unwrap_or(Stop::Now) };
            let _told = end.send(listening.serve(|| {}, asked));
        });
    if let Err(error) = thread {
        return Begun::Failed(format!(
            "cannot start the server: {}",
            cli_log::kind_of(&error)
        ));
    }
    match listened.recv() {
        Ok(Begun::Listening(url)) => Begun::Listening((
            Served {
                stop: Some(stop),
                ended,
            },
            url,
        )),
        Ok(Begun::Refused(refusal)) => Begun::Refused(refusal),
        Ok(Begun::Failed(failed)) => Begun::Failed(failed),
        Err(_) => Begun::Failed("the server ended before it listened".to_owned()),
    }
}
