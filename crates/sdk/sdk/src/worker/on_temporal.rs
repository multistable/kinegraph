// SPDX-License-Identifier: Apache-2.0
//! The worker for the Temporal runner (worker §5): what a worker's code names of Temporal, a [`Temporal`], and the serving of its kinds from Temporal's queues, through `kinegraph-sdk-temporal`, whose head says what that worker does. It is built where the feature `temporal` is on.
//!
//! Laws:
//! - nothing of an attempt reaches that crate but the kind and version, and the body that settles it, which withholding has made ([`Withheld`]): each secret's value stays here (worker §2);
//! - a worker is refused its start as a [`NotStarted`], by the reason that the refusal is of, as over HTTP; and what Temporal's library ends the serving with is given back as [`NotRun::Ended`] and written in no line (security §4).

use std::collections::HashMap;
use std::ffi::OsString;
use std::io;
use std::path::Path;
use std::sync::Arc;

use runs::{MaxJobs, Settle};
use sdk_temporal::{Named, NotTold, Of, Told, Work};

use super::{Carried, Kinds, NotRun, Worker, secrets_folder};
use crate::{NotStarted, Unstarted, Withheld};

/// What a worker's code names of Temporal, which a worker that serves the Temporal runner reads, and one that serves the local runner does not: how Temporal is reached, and the queue of each namespace of its kinds.
///
/// It names nothing until each is named, as `Temporal::default().address("127.0.0.1:7233")`. Each of the first five wins over its variable of settings §2, which is then not read. A file is named by its path, and a relative one is read from the folder that the program runs in when the worker starts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Temporal {
    /// What is named.
    named: Named,
}

impl Temporal {
    /// Returns it with where Temporal is reached, a host and a port, as `127.0.0.1:7233`, which wins over `KINEGRAPH_RUNNER_TEMPORAL_ADDRESS`.
    #[must_use]
    pub fn address(mut self, address: &str) -> Self {
        self.named.address = Some(address.to_owned());
        self
    }

    /// Returns it with the Temporal namespace, which wins over `KINEGRAPH_RUNNER_TEMPORAL_NAMESPACE`.
    #[must_use]
    pub fn temporal_namespace(mut self, namespace: &str) -> Self {
        self.named.temporal_namespace = Some(namespace.to_owned());
        self
    }

    /// Returns it with whether Temporal is spoken to over TLS, which wins over `KINEGRAPH_RUNNER_TEMPORAL_TLS`.
    #[must_use]
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "the setting is a boolean, `true` or `false` in its variable too, and the method's name says of what"
    )]
    pub fn tls(mut self, tls: bool) -> Self {
        self.named.tls = Some(tls);
        self
    }

    /// Returns it with the file of certificates against which Temporal's is verified, which wins over `KINEGRAPH_RUNNER_TEMPORAL_CA`.
    #[must_use]
    pub fn ca(mut self, file: &Path) -> Self {
        self.named.ca = Some(file.to_owned());
        self
    }

    /// Returns it with the file that holds the API key, which wins over `KINEGRAPH_RUNNER_TEMPORAL_API_KEY_FILE`.
    #[must_use]
    pub fn api_key_file(mut self, file: &Path) -> Self {
        self.named.api_key_file = Some(file.to_owned());
        self
    }

    /// Returns it with the name of the queue of one namespace of kinds, where that is not the namespace's own name. `{space}` in it stands for the space's name, which [`Worker::space`] names, or else `KINEGRAPH_SPACE`. A namespace that the worker carries no kind of says nothing.
    #[must_use]
    pub fn queue(mut self, namespace: &str, name: &str) -> Self {
        (self.named.queues).insert(namespace.to_owned(), name.to_owned());
        self
    }
}

/// Serves the Temporal runner with `kinds`, the kinds that `worker` carries, until `stop` ends, holding `max_jobs` attempts at once on each queue, told by `variables` and by what the worker's code names.
///
/// # Errors
///
/// [`NotRun::NotStarted`] where what the worker is told refuses its start, and [`NotRun::Ended`] where Temporal's library makes no worker or ends one with an error.
pub(super) async fn served(
    worker: &Worker,
    kinds: Kinds,
    max_jobs: MaxJobs,
    variables: &HashMap<OsString, OsString>,
    stop: impl Future<Output = ()>,
) -> Result<(), NotRun> {
    let started_in = std::env::current_dir();
    let named = Named {
        space: worker.space.clone(),
        ..worker.temporal.named.clone()
    };
    let namespaces = (kinds.iter())
        .filter_map(|(kind, _)| kind.kind().namespace().map(ToOwned::to_owned))
        .collect();
    let folder = || started_in.as_ref().ok().cloned();
    let told = Told::read(&named, &namespaces, variables, &folder)
        .map_err(|refused| NotRun::NotStarted(not_started(refused)))?;
    let handed = handed(kinds, variables, started_in.as_deref()).map_err(NotRun::NotStarted)?;
    let serving = sdk_temporal::serve(&told, handed, max_jobs, worker.pace.beat, stop);
    (serving.await).map_err(|ended| NotRun::Ended(ended.to_string()))
}

/// Returns each of `kinds` as the worker for Temporal hands it a job, each with the folder of secrets that `variables` name.
///
/// # Errors
///
/// Where that folder cannot be named, as [`secrets_folder`] says.
pub(super) fn handed(
    kinds: Kinds,
    variables: &HashMap<OsString, OsString>,
    started_in: Result<&Path, &io::Error>,
) -> Result<Vec<Served>, NotStarted> {
    let secrets = secrets_folder(variables, started_in)?.map(Arc::from);
    let handed = kinds.into_iter().map(|(kind, carried)| Served {
        kind: kind.0,
        carried,
        secrets: secrets.clone(),
    });
    Ok(handed.collect())
}

/// Returns the refusal of a start as the library says one, by the command line's reason.
fn not_started(refused: NotTold) -> NotStarted {
    let NotTold { of, said } = refused;
    match of {
        Of::Variable { variable, expected } => {
            let details = [("variable", variable), ("expected", &expected)];
            NotStarted::new(said, Unstarted::InvalidVariable, &details)
        }
        Of::Argument { argument, expected } => {
            let details = [("argument", argument), ("expected", &expected)];
            NotStarted::new(said, Unstarted::InvalidArgument, &details)
        }
        Of::NoSpace => NotStarted::new(said, Unstarted::NoSpace, &[]),
    }
}

/// A kind that the worker carries, as the worker for Temporal hands it a job.
pub(super) struct Served {
    /// The kind and version, as a node writes them.
    kind: String,
    /// The kind.
    carried: Arc<dyn Carried>,
    /// The folder of secrets, where one is named.
    secrets: Option<Arc<Path>>,
}

/// The body that settles an attempt, each secret's value withheld from it.
pub(super) struct Body(Withheld);

impl AsRef<Settle> for Body {
    fn as_ref(&self) -> &Settle {
        self.0.body()
    }
}

impl Work for Served {
    type Body = Body;

    fn kind(&self) -> &str {
        &self.kind
    }

    fn attempt<'a>(&'a self, job: &'a runs::Job) -> sdk_temporal::Attempted<'a, Body> {
        Box::pin(async move {
            let attempted = self.carried.attempt(job, self.secrets.as_deref()).await;
            attempted
                .map(Body)
                .map_err(|crate::NotInForm| sdk_temporal::NotInForm)
        })
    }
}
