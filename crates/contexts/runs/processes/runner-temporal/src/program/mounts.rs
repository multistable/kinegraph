// SPDX-License-Identifier: Apache-2.0
//! The programs of a run's mounted processes, as the run's program starts, hears and cancels them (Temporal runner §6). Each is started so that Temporal leaves it alone when the run's program ends, and so that Temporal's request that the run's program be cancelled does not reach it; a timer of the run's own settles its attempt at the deadline, counted from the program's time as it asks for the start; and it is asked to be cancelled once Temporal has said that it started.

use std::mem;

use runs::{AttemptKey, Emitted, Firing, JobKey, LimitFailure, Occurrence, Settled};
use temporalio_common::UntypedWorkflow;
use temporalio_sdk::{
    ChildWorkflowOptions, ParentClosePolicy, WorkflowCancellationToken, WorkflowIdReusePolicy,
};

use super::asking::{raw_of, timer, trace};
use super::carried::{Arrived, Carried};
use super::heard::{Heard, Said};
use crate::untaken::Untaken;
use crate::{Mounted, ProgramId};

/// The program of one mounted process, which the run's program keeps from its start until the run's end, so that it knows the job that a signal names after the process closed too.
pub(super) struct Mount {
    /// The key of the one attempt at its work.
    attempt: AttemptKey,
    /// The firing whose work it is.
    firing: Firing,
    /// The program's id.
    program: ProgramId,
    /// The cancellation of the timer of its deadline: cancelled once its attempt settled or its process closed, after which the deadline settles nothing.
    deadline: WorkflowCancellationToken,
    /// How far its start is.
    start: Start,
}

/// How far the start of the program of a mounted process is.
enum Start {
    /// It was asked for, and Temporal has not answered.
    Asked,
    /// It was asked for, Temporal has not answered, and the program is to be cancelled once it has.
    AskedAndToCancel,
    /// Temporal has said that the program started.
    Answered,
}

impl Carried {
    /// Asks for the start of the program of `mounted`, and for the timer of its deadline: how long its job may take, counted from the program's time as it asks for both, the instant at which the attempt is handed out (worker §5).
    pub(super) fn mount(&mut self, mounted: &Mounted) {
        let argument = mounted.argument(&trace(&self.ctx)).as_ref().map(raw_of);
        let (program, type_name) = (mounted.id(), mounted.type_name());
        let options = ChildWorkflowOptions::builder()
            .workflow_id(program.as_str().to_owned())
            .task_queue(mounted.queue().to_owned())
            .cancellation_token(WorkflowCancellationToken::new())
            .parent_close_policy(ParentClosePolicy::Abandon)
            .id_reuse_policy(WorkflowIdReusePolicy::RejectDuplicate)
            .execution_timeout(mounted.limit())
            .build();
        let (ctx, job) = (self.ctx.clone(), mounted.job().clone());
        self.unanswered = self.unanswered.saturating_add(1);
        self.open.push(Box::pin(async move {
            let Some(argument) = argument else {
                return Arrived::Untaken(Untaken::JobUnwritten);
            };
            let start =
                ctx.start_child_workflow(UntypedWorkflow::new(type_name), argument, options);
            match start.await {
                Ok(_) => Arrived::Mounted(job),
                Err(_) => Arrived::Untaken(Untaken::NotMounted),
            }
        }));

        let deadline = WorkflowCancellationToken::new();
        let options = timer(mounted.limit(), &deadline);
        let (ctx, job) = (self.ctx.clone(), mounted.job().clone());
        self.open.push(Box::pin(async move {
            ctx.timer(options).await;
            Arrived::Deadline(job)
        }));
        let mount = Mount {
            attempt: mounted.attempt().clone(),
            firing: mounted.firing(),
            program,
            deadline,
            start: Start::Asked,
        };
        self.mounts.insert(mounted.job().clone(), mount);
    }

    /// Takes Temporal's word that the program of `job` started, and asks that it be cancelled where a step asked so before.
    pub(super) fn mounted(&mut self, job: &JobKey) {
        self.answered();
        let Some(mount) = self.mounts.get_mut(job) else {
            return;
        };
        match mem::replace(&mut mount.start, Start::Answered) {
            Start::AskedAndToCancel => self.cancel(job),
            Start::Asked | Start::Answered => {}
        }
    }

    /// Asks that the program of `job` be cancelled, by its id, at once where Temporal has said that it started and once it says so where it has not, and cancels the timer of its deadline. What Temporal answers changes nothing: a program that has ended is not there to cancel.
    pub(super) fn cancel(&mut self, job: &JobKey) {
        let Some(mount) = self.mounts.get_mut(job) else {
            return;
        };
        mount.deadline.cancel();
        match mount.start {
            Start::Asked | Start::AskedAndToCancel => mount.start = Start::AskedAndToCancel,
            Start::Answered => {
                let (ctx, program) = (self.ctx.clone(), mount.program.clone());
                self.unanswered = self.unanswered.saturating_add(1);
                self.open.push(Box::pin(async move {
                    let program = ctx.external_workflow(program.as_str(), None);
                    let _ = program.cancel(None).await;
                    Arrived::CancelAnswered
                }));
            }
        }
    }

    /// Takes an answer of Temporal's of the start or of the cancel of a mounted process's program.
    pub(super) const fn answered(&mut self) {
        self.unanswered = self.unanswered.saturating_sub(1);
    }

    /// Takes Temporal's refusal of the start of a mounted process's program once the run takes no occurrence more, as the answer that the program's end waits for. The server says it, since a program of that id is there and should not be.
    pub(super) fn refused(&mut self) {
        self.answered();
        let why = Untaken::NotMounted.says();
        self.says(&format!("takes nothing more, and its program ends: {why}"));
    }

    /// Says `what` of the run at `error`, with its space, once for each task in which the program comes to it, and not again at a replay.
    fn says(&self, what: &str) {
        if !self.ctx.is_replaying() {
            let (run, space) = (&self.run.0, self.space.as_str());
            log::error!("the run {run} of the space {space} {what}");
        }
    }

    /// Returns the settlement of the attempt at the work of `job` at its deadline, as `attempt.timed_out`, or none where the attempt settled or the process closed before: a timer that is cancelled in the task in which it ends is handed as ended.
    pub(super) fn past_deadline(&self, job: &JobKey) -> Option<Occurrence> {
        let mount = (self.mounts.get(job)).filter(|mount| !mount.deadline.is_cancelled())?;
        Some(Occurrence::AttemptSettled {
            key: mount.attempt.clone(),
            settlement: Settled::Made(LimitFailure::TimedOut.made()),
        })
    }

    /// Returns the occurrence that `heard` is: an emission, or that the attempt at a mounted process's work settled, which cancels the timer of its deadline. None where the signal cannot be read, or names a job of no mounted process that the run asked for: the server says so at `error`, with nothing of what the signal holds, once for each task that takes it and not again at a replay, and nothing of the run changes.
    pub(super) fn occurrence_of(&self, heard: &Heard) -> Option<Occurrence> {
        let why = match heard.read() {
            None => "it cannot be read",
            Some((job, said)) => match self.mounts.get(&job) {
                Some(mount) => return Some(mount.occurrence_of(said)),
                None => "it names no job of a mounted process of the run's",
            },
        };
        let name = heard.name();
        self.says(&format!("takes nothing of a signal `{name}`: {why}"));
        None
    }
}

impl Mount {
    /// Returns the occurrence that `said`, of this mounted process's work, is. The one that settles its attempt cancels the timer of its deadline.
    fn occurrence_of(&self, said: Said) -> Occurrence {
        match said {
            Said::Emission { id, port, payload } => Occurrence::Emitted(Emitted {
                id,
                firing: self.firing.clone(),
                port,
                payload,
            }),
            Said::Ended(settlement) => {
                self.deadline.cancel();
                Occurrence::AttemptSettled {
                    key: self.attempt.clone(),
                    settlement,
                }
            }
        }
    }
}
