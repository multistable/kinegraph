// SPDX-License-Identifier: Apache-2.0
//! The worker that carries a program's kinds, one for each kind and version, the lock file of their manifests, which the program gives where it is asked for its manifests (manifest §5), and the jobs that it takes, does and settles (worker §1 to §5).
//!
//! A program carries its kinds in one [`Worker`], and awaits [`Worker::run`] on a runtime that its `main` owns. Started with `--manifests` as its last argument, the program writes the lock file of its kinds' manifests, before it reads anything that a worker is told. Otherwise it is a worker until `SIGINT` or `SIGTERM`, for the runner that `KINEGRAPH_RUNNER_KIND` names, or the local one where it is not set (worker §5). For the local runner it is told its server, its space and its credential where it starts, asks the server for jobs of its kinds, and for each job it is handed does one attempt, beats for it while the work runs, and settles it. For the Temporal runner it takes its jobs from Temporal's queues, by the library's part for Temporal, which a build with the feature `temporal` has (`src/worker/on_temporal.rs`). [`Worker::serve`] is that worker, until a stop that its caller gives.
//!
//! Laws, of whichever runner it serves:
//! - that it carries a kind, that no two are of one kind and version, and how many attempts it holds at once are judged first, then the word of its runner, and then what it is told for that runner; of what it is told for the other, by a variable or by its code, it reads nothing (worker §5);
//! - what it returns is a future that need not be `Send`, in a build with the part for Temporal and in one without, since Temporal's library gives none that is: a program awaits it on the task of its `main`, and `tokio::spawn` does not take it.
//!
//! Laws, of a worker that serves the local runner; those of one that serves the Temporal runner are in the head of `kinegraph-sdk-temporal`:
//! - a job is asked for only where a slot is free, and a slot counts until its attempt is over: its settlement answered, or its work dropped where it settles nothing;
//! - the work of an attempt whose beat is answered `stop`, `unknown` or a verdict that this build does not know, or whose deadline passes, is dropped, and the attempt settles nothing (worker §3, §4); a settlement answered with a verdict that this build does not know does nothing more for the attempt, as `accepted` does (worker §3);
//! - a call that is refused as `transient` or `unauthenticated`, or that no reply came to, is asked again, after the refusal's wait or else a wait that doubles from 1 second to 30;
//! - a `beat` or a `settle` that is refused otherwise, or whose reply is not read, as one to `settle` whose verdict is known and that is not in that verdict's form, or one to either whose `verdict` is no text, ends its attempt alone, as a verdict that this build does not know does (worker §3): the work of an attempt whose beat meets it is dropped and the attempt settles nothing, nothing more is done for one whose settlement meets it, and the worker says so once and goes on;
//! - a `take` that is refused otherwise ends the worker with its refusal, and so does a job not in form, as a reply not read, and a `take` reply that holds a job that this build cannot read, which is that refusal already: the worker stops taking, drops the work of every attempt that it holds, and settles nothing;
//! - each attempt finds its secrets under the folder that `KINEGRAPH_SECRETS` named at the start, a relative path from the folder that the program ran in then, and each of their values, where it stands as it was given, is withheld from what it settles (worker §2);
//! - a `take` that holds and is refused as `unavailable` is asked once more at once, holding nothing open, and holds again once the refusal's wait has passed (worker §5); that one refused as `unavailable` too is asked again as any refusal that may mend is, and across it the worker says once that it waits and once that the call is answered again;
//! - a line that the worker says of an attempt names it by its run, its node and its tag's SHA-256, and nothing else of the job, and says a violation without its place (security §4); the lines go to the `log` facade, as warnings, so that a program that installs no logger writes none;
//! - a stopped worker takes nothing more, drops the work of its attempts and settles nothing: the engine ends them as lost or timed out, and the node's `retry` tries them again (worker §4); it says so of every attempt that it was handed, whether or not the attempt's work was first polled, and a stop runs no step of a handler.
//!
//! This build leaves out a beat while a settlement is asked again, in both libraries: a `settle` refused for more than 90 seconds loses its attempt, against worker §4.
//!
//! The worker and the Python package's are twins, whose tests bear the same names, and they differ in these ways, each for its reason:
//! - the twin `a_worker_finds_its_secrets_under_the_folder_that_its_variable_names` does not move the folder that the program runs in between attempts, which a test in the tests' own process cannot do, where Python's moves it at each call; `the_folder_of_secrets_is_named_from_the_folder_that_the_program_runs_in` holds the join against the folder that the program started in;
//! - Python's `test_the_manifests_are_written_as_one_lock_file_sorted_as_text` and `test_two_kinds_of_one_kind_and_version_write_no_lock_file` run the program and read what it writes, where their twins, `a_lock_file_lists_its_kinds_by_kind_and_then_by_version` and `a_worker_of_no_lock_file_gives_none_and_says_why` of `tests/sdk/lock_files.rs`, ask [`Worker::lock_file`], which Python has not, and the second refuses a kind of no manifest too, which Python's `effect` refuses as it makes the kind;
//! - Python's worker finds Temporal's library as it runs, where a Rust program is built with it or without it, so that here a worker is without its part for Temporal where its build is; the heads of `src/worker/tests/runner.rs` and `src/worker/tests/on_temporal.rs` name the tests that differ for it;
//! - Python's worker for the Temporal runner whose code names an address, a queue or another of Temporal's rows is a class of its own, `kinegraph.sdk.temporal.Worker`, where [`Worker`] here names them, by its method `temporal`;
//! - of a try that has not reached Temporal, Python's worker says `no connection was made` where this one says that Temporal refused it, by its status's code, or that Temporal's certificate, or the name in it, is not verified: Python's library raises one error for these and for every other connection that it cannot make, which its text alone tells apart, and neither worker is told a cause by a text; a name that is not found each looks up by itself, and says alike;
//! - where Temporal's library makes no worker, or ends one with an error, `run()` gives [`NotRun::Ended`], where Python raises the library's own error;
//! - a worker of no kind is refused with the details `{"argument": "carry", "expected": "one kind at least"}`, where Python's name its argument, `handlers`, since each names the argument that its own code takes;
//! - `take`'s bounds are its types' here, `runs::MaxJobs` and `runs::WaitSeconds`, which `a_count_of_jobs_is_read_from_1_to_100_and_no_other` and `a_wait_is_read_from_0_to_60_seconds_and_no_more` of the runs crate's tests hold to `Take`'s schema, where Python reads both from its model through `kinegraph.formats.model.bounds`, as `kinegraph.sdk.serving` is imported, so Python's `test_a_field_with_no_whole_least_and_most_is_refused_where_its_bounds_are_read` of `python/kinegraph/tests/formats/test_model.py` has no twin;
//! - what `a_worker_beats_within_its_page_and_waits_as_its_module_says` reads differs from what its Python twin reads, as the head of `server.rs` says with the waits that it is about;
//! - a deadline in the year `0000` is an instant by types §2.6, which the worker reads, where Python's `datetime` has no such year and its worker takes a `take` reply that holds one as a reply not read; no server writes that year;
//! - a handler's future cannot end cancelled by itself, so Python's crash of work that ends cancelled unasked has no twin;
//! - work is cancelled by dropping its future, at once, where Python's cancelled work may run on until it ends;
//! - the library installs no logger, so a program that installs none writes nothing, where Python's last resort writes a warning on standard error;
//! - `take`'s `name` is an empty text, where Python sends the machine's name, until the server first reads a worker's name;
//! - `run()` returns where Python's ends the program: the program's `main` gives the status, and says the error;
//! - where the lock file's line is not written, or no handler for `SIGINT` or `SIGTERM` is given, `run()` gives [`NotRun::NotWritten`] or [`NotRun::NotStoppable`], where Python raises its own `OSError`, and where `KINEGRAPH_SECRETS` is relative and the folder that the program runs in cannot be read, the start is refused as `invalid_variable`, where Python raises its own `OSError`;
//! - tokio's handlers of the two signals stay for as long as the process does, so a signal after `run()` returns no longer ends the program by itself, where Python gives the signals back.

mod attempting;
#[cfg(feature = "temporal")]
mod on_temporal;
mod runner;
mod serving;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::future::Future;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;

use graphs::{KindAndVersion, LockFile, Manifest, One};
use reach::resolved;
use runs::{MaxJobs, ServerRunner};
use schemars::JsonSchema;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::secret::NotInForm;
use crate::{Effect, NotAnEffect, NotStarted, Refused, Server, Unstarted, Withheld};
#[cfg(feature = "temporal")]
pub use on_temporal::Temporal;
use serving::Pace;

/// The work of one attempt, as a carried kind does it: the body that settles it, withheld, or the job refused as not in form.
type Attempted<'a> = Pin<Box<dyn Future<Output = Result<Withheld, NotInForm>> + Send + 'a>>;

/// Each kind's manifest beside the kind.
type Manifested = Vec<(graphs::Effect, Arc<dyn Carried>)>;

/// Each kind by its kind and version, as a job names it.
type Kinds = Vec<(KindAndVersion, Arc<dyn Carried>)>;

/// A kind as a worker carries it, whatever its handler takes and gives.
trait Carried: Send + Sync {
    /// Returns the kind's manifest, worked out of its code and of what is stated beside it.
    fn stated(&self) -> Result<graphs::Effect, NotAnEffect>;

    /// Does one attempt at a job, with the folder of secrets.
    fn attempt<'a>(&'a self, job: &'a runs::Job, secrets: Option<&'a Path>) -> Attempted<'a>;
}

impl<C, O> Carried for Effect<C, O>
where
    C: Serialize + DeserializeOwned + JsonSchema + Send + Sync + 'static,
    O: Serialize + JsonSchema + Send + Sync + 'static,
{
    fn stated(&self) -> Result<graphs::Effect, NotAnEffect> {
        Effect::stated(self)
    }

    fn attempt<'a>(&'a self, job: &'a runs::Job, secrets: Option<&'a Path>) -> Attempted<'a> {
        Box::pin(Effect::attempt(self, job, secrets))
    }
}

/// The kinds that a program carries, each made by [`effect`](crate::effect), and how it is run.
///
/// A program makes one of its kinds and carries each, as `Worker::default().carry(refund).carry(fee)`, names its server and its space where its code names them, or, in a build with the feature `temporal`, what its code names of Temporal, and the attempts that it holds at once, one where it names none. One program serves the runner that `KINEGRAPH_RUNNER_KIND` names: the local one, or, in a build with that feature, the Temporal one.
pub struct Worker {
    /// The kinds, in the order in which they were carried.
    carried: Vec<Arc<dyn Carried>>,
    /// The server's address, where the code names it.
    server: Option<String>,
    /// The space whose jobs the worker takes, where the code names it.
    space: Option<String>,
    /// How many attempts the worker holds at once.
    max_jobs: u8,
    /// How often the worker beats, and how long it waits before it asks a refused call again.
    pace: Pace,
    /// What the code names of Temporal.
    #[cfg(feature = "temporal")]
    temporal: Temporal,
}

impl Default for Worker {
    /// Returns a worker of no kind, which holds one attempt at a time and is told by its variables alone.
    fn default() -> Self {
        Self {
            carried: Vec::new(),
            server: None,
            space: None,
            max_jobs: MaxJobs::FEWEST.jobs(),
            pace: Pace::default(),
            #[cfg(feature = "temporal")]
            temporal: Temporal::default(),
        }
    }
}

impl Worker {
    /// Returns the worker with one more kind.
    #[must_use]
    pub fn carry<C, O>(mut self, kind: Effect<C, O>) -> Self
    where
        C: Serialize + DeserializeOwned + JsonSchema + Send + Sync + 'static,
        O: Serialize + JsonSchema + Send + Sync + 'static,
    {
        self.carried.push(Arc::new(kind));
        self
    }

    /// Returns the worker with the server's address that its code names, which wins over `KINEGRAPH_SERVER`.
    #[must_use]
    pub fn server(self, address: &str) -> Self {
        Self {
            server: Some(address.to_owned()),
            ..self
        }
    }

    /// Returns the worker with the space whose jobs it takes, which wins over `KINEGRAPH_SPACE`. A worker that serves the Temporal runner has a space only where the name of a queue writes `{space}`.
    #[must_use]
    pub fn space(self, space: &str) -> Self {
        Self {
            space: Some(space.to_owned()),
            ..self
        }
    }

    /// Returns the worker with how many attempts it holds at once, which is from 1 to 100, as `take` asks for its `max_jobs`. A worker that serves the Temporal runner holds as many on each of its queues.
    #[must_use]
    pub fn max_jobs(self, max_jobs: u8) -> Self {
        Self { max_jobs, ..self }
    }

    /// Returns the worker with what its code names of Temporal, which it reads where it serves the Temporal runner alone.
    #[cfg(feature = "temporal")]
    #[must_use]
    pub fn temporal(self, temporal: Temporal) -> Self {
        Self { temporal, ..self }
    }

    /// Returns the lock file of the kinds that the worker carries: one manifest for each kind and version, sorted by kind and then by version, each compared as text, written as one line of JSON (manifest §5).
    ///
    /// # Errors
    ///
    /// Where a kind's manifest cannot be worked out, or two kinds are of one kind and version, with the reason.
    pub fn lock_file(&self) -> Result<String, NotCarried> {
        let kinds = (self.stated()?.into_iter())
            .map(|(stated, _)| Manifest::Effect(stated))
            .collect();
        // No input is known to reach this arm: a lock file's maps are keyed by text, and serde_json writes every value that a manifest holds. It stands because the writer's type can fail.
        serde_json::to_string(&LockFile { lock: One, kinds }).map_err(|error| {
            NotCarried::NotAnEffect(NotAnEffect::because(format!(
                "the lock file cannot be written: {error}"
            )))
        })
    }

    /// Returns each kind's manifest beside the kind, sorted by kind and then by version, each compared as text, or why the worker gives none.
    fn stated(&self) -> Result<Manifested, NotCarried> {
        let mut stated = (self.carried.iter())
            .map(|kind| kind.stated().map(|stated| (stated, Arc::clone(kind))))
            .collect::<Result<Vec<_>, _>>()
            .map_err(NotCarried::NotAnEffect)?;
        stated.sort_by(|(first, _), (second, _)| {
            (&first.kind.0, &first.version.0).cmp(&(&second.kind.0, &second.version.0))
        });
        for pair in stated.windows(2) {
            if let [(first, _), (second, _)] = pair
                && (&first.kind, &first.version) == (&second.kind, &second.version)
            {
                return Err(NotCarried::Twice {
                    kind: KindAndVersion::of(&first.kind, &first.version).0,
                });
            }
        }
        Ok(stated)
    }

    /// Runs the program as its arguments ask. It needs a runtime whose sockets, time and signals are enabled, as tokio's `enable_all` enables them: the program's `main` owns it, and the library makes none.
    ///
    /// Started with `--manifests` as its last argument, it writes one line to standard output, the lock file of its kinds' manifests, as [`Worker::lock_file`] gives it, and returns. It reads nothing that a worker is told, takes no job and asks no server.
    ///
    /// Started otherwise, it is the worker that [`Worker::serve`] is, over the program's own variables, until `SIGINT` or `SIGTERM` stops it, and then returns. The program awaits it on the task of its `main`, since the future is not `Send`; and where it serves the Temporal runner, let the runtime end with it, as [`Worker::serve`] says. tokio's handlers of the two signals stay for as long as the process does. A panic of a kind's code settles its attempt as `attempt.crashed`; where its message is written is in the head of `src/effect.rs`.
    ///
    /// # Errors
    ///
    /// [`NotRun::NotCarried`] where a kind is not an effect or two are of one kind and version, [`NotRun::NotWritten`] where the line is not written, [`NotRun::NotStoppable`] where the process gives no handler for either signal, and what [`Worker::serve`] gives.
    pub fn run(&self) -> Pin<Box<dyn Future<Output = Result<(), NotRun>> + '_>> {
        Box::pin(self.ran())
    }

    /// Runs the program as its arguments ask, as [`Worker::run`] says.
    async fn ran(&self) -> Result<(), NotRun> {
        if manifests_asked(std::env::args_os()) {
            let line = self.lock_file().map_err(NotRun::NotCarried)?;
            #[expect(
                clippy::disallowed_methods,
                reason = "the lock file is the one output of a program asked for its manifests, and this is the program's entry"
            )]
            let mut out = io::stdout().lock();
            return (out.write_all(format!("{line}\n").as_bytes()))
                .and_then(|()| out.flush())
                .map_err(NotRun::NotWritten);
        }
        let stop = signalled().map_err(NotRun::NotStoppable)?;
        self.serve(&std::env::vars_os().collect(), stop).await
    }

    /// Is a worker for the runner that `KINEGRAPH_RUNNER_KIND` names, the local one where it is not set, until `stop` resolves, or until what it serves ends it (worker §1 to §5).
    ///
    /// `variables` are the program's environment, as `std::env::vars_os` gives it. They name the runner, `local` or `temporal`, and the folder of secrets in `KINEGRAPH_SECRETS`: none where it is unset or empty, and a relative path from the folder that the program runs in when the worker starts. Of the process the worker reads no argument and no signal, and the folder that the program runs in, once, as it starts, for a path that is relative. The future is not `Send`, so it is awaited on the caller's task.
    ///
    /// For the local runner the variables tell it as [`Server::told`] says, and of the process's environment it reads only the two variables of certificates, where `variables` holds neither and the server is reached by `https://`, as that says. Each attempt runs on a task of its own, so the runtime is the program's. It ends of itself where a `take` is refused in a way that asking again does not mend.
    ///
    /// For the Temporal runner, which a build with the feature `temporal` serves, the variables of Temporal's rows tell it, and what the code names by `Worker::temporal` wins over them. What it does until its stop, and at it, `kinegraph-sdk-temporal`'s `serve` says. Let the runtime end with the serving: where Temporal's library does not end its worker at the stop, as where Temporal is away, each poll that it left open may still take one job, which is given no work. It ends of itself where Temporal's library makes no worker or ends one with an error.
    ///
    /// # Errors
    ///
    /// [`NotRun::NotCarried`] where a kind is not an effect or two are of one kind and version; [`NotRun::NotStarted`] where it carries no kind, or `max_jobs` is not from 1 to 100, each as `invalid_argument`, where `KINEGRAPH_RUNNER_KIND` holds anything but one of the two words, or holds `temporal` in a build without the feature, as `invalid_variable`, where what the worker is told for its runner would refuse a leaf of the command line or a server of the Temporal runner, and where `KINEGRAPH_SECRETS` is relative and the folder that the program runs in cannot be read, as `invalid_variable`; [`NotRun::NotServed`] where the server refused a `take` in a way that asking again does not mend, or handed out a job not in form, which is refused as a reply that is not read; [`NotRun::Ended`] where Temporal's library made no worker, or ended one with an error.
    pub fn serve<'a, S>(
        &'a self,
        variables: &'a HashMap<OsString, OsString>,
        stop: S,
    ) -> Pin<Box<dyn Future<Output = Result<(), NotRun>> + 'a>>
    where
        S: Future<Output = ()> + 'a,
    {
        Box::pin(self.served(variables, stop))
    }

    /// Is a worker for the runner that it is told, as [`Worker::serve`] says: what no runner changes is judged first, then the runner's word, and then what the worker is told for that runner.
    async fn served(
        &self,
        variables: &HashMap<OsString, OsString>,
        stop: impl Future<Output = ()>,
    ) -> Result<(), NotRun> {
        let stated = self.stated().map_err(NotRun::NotCarried)?;
        if stated.is_empty() {
            return Err(NotRun::NotStarted(NotStarted::new(
                "the worker carries no kind: give it one kind at least".to_owned(),
                Unstarted::InvalidArgument,
                &[("argument", "carry"), ("expected", "one kind at least")],
            )));
        }
        let Some(max_jobs) = MaxJobs::new(self.max_jobs) else {
            let (fewest, most) = (MaxJobs::FEWEST.jobs(), MaxJobs::MOST.jobs());
            let expected = format!("a whole number from {fewest} to {most}");
            return Err(NotRun::NotStarted(NotStarted::new(
                format!("`max_jobs` is {}: name {expected}", self.max_jobs),
                Unstarted::InvalidArgument,
                &[("argument", "max_jobs"), ("expected", &expected)],
            )));
        };
        let kinds = (stated.into_iter())
            .map(|(stated, carried)| (KindAndVersion::of(&stated.kind, &stated.version), carried))
            .collect();
        match runner::named(variables).map_err(NotRun::NotStarted)? {
            ServerRunner::Local => (self.served_over_http(kinds, max_jobs, variables, stop)).await,
            #[cfg(feature = "temporal")]
            ServerRunner::Temporal => {
                on_temporal::served(self, kinds, max_jobs, variables, stop).await
            }
            #[cfg(not(feature = "temporal"))]
            ServerRunner::Temporal => Err(NotRun::NotStarted(runner::without_its_part())),
        }
    }

    /// Serves the local runner with `kinds` until `stop` ends, by the three calls to the server that it is told.
    async fn served_over_http(
        &self,
        kinds: Kinds,
        max_jobs: MaxJobs,
        variables: &HashMap<OsString, OsString>,
        stop: impl Future<Output = ()>,
    ) -> Result<(), NotRun> {
        let told = Server::told(self.server.as_deref(), self.space.as_deref(), variables)
            .map_err(NotRun::NotStarted)?;
        let started_in = std::env::current_dir();
        let secrets =
            secrets_folder(variables, started_in.as_deref()).map_err(NotRun::NotStarted)?;
        let serving = serving::Serving::new(told, kinds, max_jobs, secrets, self.pace);
        serving.served(stop).await.map_err(NotRun::NotServed)
    }
}

/// Returns whether the program is asked for its manifests: whether its last argument, after its own name, is `--manifests`.
fn manifests_asked(arguments: impl IntoIterator<Item = OsString>) -> bool {
    arguments
        .into_iter()
        .skip(1)
        .last()
        .is_some_and(|last| last == "--manifests")
}

/// Returns the folder of secrets that `KINEGRAPH_SECRETS` names among `variables`, or none where it is unset or empty, or the refusal of the start where it is relative and `started_in`, the folder that the program runs in, cannot be read (worker §2, settings §1).
fn secrets_folder(
    variables: &HashMap<OsString, OsString>,
    started_in: Result<&Path, &io::Error>,
) -> Result<Option<PathBuf>, NotStarted> {
    let Some(named) = variables
        .get(OsStr::new("KINEGRAPH_SECRETS"))
        .filter(|named| !named.is_empty())
    else {
        return Ok(None);
    };
    let folder = || started_in.ok().map(Path::to_path_buf);
    let found = resolved(Path::new(named), &folder).ok_or_else(|| {
        let why = started_in.err().map_or_default(ToString::to_string);
        NotStarted::new(
            format!(
                "KINEGRAPH_SECRETS names a relative path, and the folder that the program runs in cannot be read ({why}): name an absolute path"
            ),
            Unstarted::InvalidVariable,
            &[
                ("variable", "KINEGRAPH_SECRETS"),
                ("expected", "an absolute path"),
            ],
        )
    })?;
    Ok(Some(found))
}

/// Returns what resolves at the first `SIGINT` or `SIGTERM`, or why the process gives no handler for one.
#[cfg(unix)]
fn signalled() -> io::Result<impl Future<Output = ()>> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    Ok(async move {
        let _ = serving::first(interrupt.recv(), terminate.recv()).await;
    })
}

/// Returns what resolves at the first interruption, as the system names one.
#[cfg(not(unix))]
fn signalled() -> io::Result<impl Future<Output = ()>> {
    Ok(async {
        let _ = tokio::signal::ctrl_c().await;
    })
}

/// What keeps a worker from giving the lock file of the kinds that it carries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotCarried {
    /// A kind's manifest cannot be worked out.
    NotAnEffect(NotAnEffect),
    /// Two kinds are of one kind and version, and a lock file holds one manifest for each.
    Twice {
        /// The kind and its version, as a node writes them.
        kind: String,
    },
}

impl fmt::Display for NotCarried {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAnEffect(refused) => refused.fmt(formatter),
            Self::Twice { kind } => write!(
                formatter,
                "`{kind}` is carried by two handlers: a worker carries one handler for each kind and version, and its lock file one manifest for each"
            ),
        }
    }
}

impl std::error::Error for NotCarried {}

/// Why a worker ended otherwise than at its stop: why it gave no lock file or did not start, or the refusal that it ended with.
#[derive(Debug)]
pub enum NotRun {
    /// It gives no lock file, and is no worker: a kind that it carries is not an effect, or it carries two of one kind and version.
    NotCarried(NotCarried),
    /// It did not start, as what it is told would refuse a leaf of the command line or a server of the Temporal runner, or names no runner that it serves, by the command line's reason.
    NotStarted(NotStarted),
    /// The server refused a `take` in a way that asking again does not mend, as a leaf says the refusal (command line §5); a job not in form, or a `take` reply that holds a job that this build cannot read, is a reply not read. What a `beat` or a `settle` meets ends its attempt alone.
    NotServed(Refused),
    /// Temporal's library made no worker, or ended one with an error, with its words. Only a worker that serves the Temporal runner gives it. The library's words can quote what Temporal answered, so the worker writes them in no line, and the program chooses where they go.
    Ended(String),
    /// The lock file's line was not written to standard output, with io's words. Only [`Worker::run`] gives it, asked for its manifests; [`Worker::serve`] never does.
    NotWritten(io::Error),
    /// The process gave no handler for `SIGINT` or `SIGTERM`, so that nothing could tell the worker to stop, and it was not started, with io's words. Only [`Worker::run`] gives it, before it serves; [`Worker::serve`] never does.
    NotStoppable(io::Error),
}

impl fmt::Display for NotRun {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotCarried(refused) => refused.fmt(formatter),
            Self::NotStarted(refused) => refused.fmt(formatter),
            Self::NotServed(refused) => {
                write!(formatter, "{} {}", refused.message(), refused.fix())
            }
            Self::Ended(ended) => formatter.write_str(ended),
            Self::NotWritten(error) => write!(
                formatter,
                "the lock file of the worker's kinds was not written to standard output: {error}"
            ),
            Self::NotStoppable(error) => write!(
                formatter,
                "the worker was not started, since the process gave no handler for SIGINT or SIGTERM, and nothing could tell it to stop: {error}"
            ),
        }
    }
}

impl std::error::Error for NotRun {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::NotCarried(refused) => Some(refused),
            Self::NotStarted(refused) => Some(refused),
            Self::NotServed(_) | Self::Ended(_) => None,
            Self::NotWritten(error) | Self::NotStoppable(error) => Some(error),
        }
    }
}
