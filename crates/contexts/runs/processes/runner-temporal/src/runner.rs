// SPDX-License-Identifier: Apache-2.0
//! The Temporal runner's side of [`Runner`] (Temporal runner §2): a written start is carried out by starting its run's program, which Temporal refuses a second of with the same id, whether the first is live or has ended.

use access::Space;
use runner::{Runner, Unavailable};
use runs::RunId;
use temporalio_client::errors::WorkflowStartError;
use temporalio_client::{
    Client, WorkflowIdConflictPolicy, WorkflowIdReusePolicy, WorkflowStartOptions,
};
use temporalio_common::UntypedWorkflow;

use crate::ProgramId;
use crate::crossing::raw;
use crate::program::{PROGRAM, argument};

/// The Temporal runner: what starts a written run's program on the server's queue, through a client of Temporal's.
#[derive(Clone)]
pub struct TemporalRunner {
    /// The client through which the program is started.
    client: Client,
    /// The server's queue, on which the program runs.
    queue: String,
}

impl TemporalRunner {
    /// Returns the runner that starts each run's program through `client`, on the server's queue `queue`.
    #[must_use]
    pub const fn new(client: Client, queue: String) -> Self {
        Self { client, queue }
    }
}

impl Runner for TemporalRunner {
    /// Starts the program `kinegraph.run` of the run `run` of `space`, with the id [`ProgramId::of`] and its argument `{"space", "run"}`, asking Temporal to refuse a second program of that id, live or ended: a program that was started already is answered as carried out.
    ///
    /// # Errors
    ///
    /// [`Unavailable`] where Temporal did not start the program for any other cause.
    async fn carry_out(&self, space: &Space, run: &RunId) -> Result<(), Unavailable> {
        let input = raw(&argument(space, run)).map_err(|_| Unavailable)?;
        let id = ProgramId::of(space, run);
        let options = WorkflowStartOptions::new(self.queue.clone(), id.as_str().to_owned())
            .id_reuse_policy(WorkflowIdReusePolicy::RejectDuplicate)
            .id_conflict_policy(WorkflowIdConflictPolicy::Fail)
            .build();
        let started = (self.client)
            .start_workflow(UntypedWorkflow::new(PROGRAM), input, options)
            .await;
        match started {
            Ok(_)
            | Err(WorkflowStartError::AlreadyStarted {
                run_id: _,
                source: _,
            }) => Ok(()),
            Err(not_started) => {
                log::warn!(
                    "the program of the run {} of the space {} is not started: {not_started}",
                    run.0,
                    space.as_str()
                );
                Err(Unavailable)
            }
        }
    }
}
