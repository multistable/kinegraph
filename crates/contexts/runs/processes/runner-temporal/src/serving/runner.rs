// SPDX-License-Identifier: Apache-2.0
//! The Temporal runner's side of [`Runner`] (Temporal runner §2): a written start is carried out by starting its run's program, which Temporal refuses a second of with the same id, whether the first is live or has ended; and none is, while the serving has not connected. It hands a run no message.

use std::future::{Future, ready};
use std::sync::{Arc, OnceLock};

use access::Space;
use runner::{NotAnswered, Runner, Unavailable};
use runs::{Message, MessageReply, RunId};
use temporalio_client::errors::WorkflowStartError;
use temporalio_client::{
    Client, WorkflowIdConflictPolicy, WorkflowIdReusePolicy, WorkflowStartOptions,
};
use temporalio_common::UntypedWorkflow;

use crate::ProgramId;
use crate::crossing::raw;
use crate::program::{PROGRAM, argument};

/// The Temporal runner: what starts a written run's program on the server's queue, through a client of Temporal's, once its serving has connected. [`TemporalRunner::new`] makes it with its serving.
#[derive(Clone)]
pub struct TemporalRunner {
    /// The client through which the program is started, set once the serving has connected.
    client: Arc<OnceLock<Client>>,
    /// The server's queue, on which the program runs.
    queue: String,
}

impl TemporalRunner {
    /// Returns the runner that starts each run's program through `client`, which is connected already, on the server's queue `queue`: what a test of the crate's own starts programs with, beside a worker of its own.
    #[must_use]
    pub fn over(client: Client, queue: String) -> Self {
        Self::waiting(Arc::new(OnceLock::from(client)), queue)
    }

    /// Returns the runner that starts each run's program through the client that `client` holds once the serving sets it, on the server's queue `queue`.
    pub(crate) const fn waiting(client: Arc<OnceLock<Client>>, queue: String) -> Self {
        Self { client, queue }
    }
}

impl Runner for TemporalRunner {
    /// Starts the program `kinegraph.run` of the run `run` of `space`, with the id [`ProgramId::of`] and its argument `{"space", "run"}`, asking Temporal to refuse a second program of that id, live or ended: a program that was started already is answered as carried out.
    ///
    /// # Errors
    ///
    /// [`Unavailable`] where the serving has not connected, or Temporal did not start the program for any other cause, each said at `warn`: the start stays written, and the runner's look carries it out.
    async fn carry_out(&self, space: &Space, run: &RunId) -> Result<(), Unavailable> {
        let Some(client) = self.client.get() else {
            log::warn!(
                "the program of the run {} of the space {} is not started: the serving has not connected to Temporal",
                run.0,
                space.as_str()
            );
            return Err(Unavailable);
        };
        let input = raw(&argument(space, run)).map_err(|_| Unavailable)?;
        let id = ProgramId::of(space, run);
        let options = WorkflowStartOptions::new(self.queue.clone(), id.as_str().to_owned())
            .id_reuse_policy(WorkflowIdReusePolicy::RejectDuplicate)
            .id_conflict_policy(WorkflowIdConflictPolicy::Fail)
            .build();
        let started = client
            .start_workflow(UntypedWorkflow::new(PROGRAM), input, options)
            .await;
        match started {
            Ok(_)
            | Err(WorkflowStartError::AlreadyStarted {
                run_id: _,
                source: _,
            }) => Ok(()),
            Err(_) => {
                log::warn!(
                    "the program of the run {} of the space {} is not started: Temporal's client did not start it",
                    run.0,
                    space.as_str()
                );
                Err(Unavailable)
            }
        }
    }

    /// Hands the run `run` of `space` no message, and says so at `warn`, with nothing of the message.
    ///
    /// # Errors
    ///
    /// [`NotAnswered::Unavailable`], of every message: nothing was taken.
    fn message(
        &self,
        space: &Space,
        run: &RunId,
        _message: Message,
    ) -> impl Future<Output = Result<MessageReply, NotAnswered>> + Send {
        log::warn!(
            "a message for the run {} of the space {} is not taken: the Temporal runner hands a run no message",
            run.0,
            space.as_str()
        );
        ready(Err(NotAnswered::Unavailable))
    }
}
