// SPDX-License-Identifier: Apache-2.0
//! What the task holds of a run, read back from the store where it holds none, and a step of a run (local §2, §3).

use std::collections::VecDeque;
use std::sync::Arc;

use access::Space;
use check::Graph;
use kept_deployments::KeptDeployments;
use kept_live_runs::{FirstLimit, KeptLiveRuns, NotStepped, Recorded, StepWrite, Write};
use kept_runs::KeptRuns;
use machine::{Seen, apply, record_after};
use runner::{Clock, Unavailable};
use runs::State;
use runs::record::Record;

use crate::refused::{Befell, Case, stepped, unchecked, unread};
use crate::task::{RunOf, Task, earliest};

/// What the task holds of a live run.
pub(crate) struct Known {
    /// The run's record, as the store holds it.
    pub(crate) record: Record,
    /// What a step of the run needs beside its record, where the task read it.
    pub(crate) steps: Option<Steps>,
}

/// What a step of a live run needs beside its record.
pub(crate) struct Steps {
    /// The checked graph of the run's revision.
    graph: Arc<Graph>,
    /// The run's state after the last occurrence that was taken, none before the first.
    state: Option<State>,
    /// The occurrences recorded for the run and not yet taken, in the order of their numbers.
    pub(crate) untaken: VecDeque<Recorded>,
}

impl<S, D, C> Task<S, D, C>
where
    S: KeptRuns + KeptLiveRuns,
    D: KeptDeployments,
    C: Clock,
{
    /// Makes one step of `run`, of the first occurrence recorded for it and not taken, and puts the run at the back of the queue where another is still to be taken. Where the step is kept, the held `read`s of the run are told of its record's number, and each held `take` of its space is tried again where it opened an attempt. Where it is kept, and where the store does not serve it and may have kept it, the task wakes for the limits and the timers that it sets, as [`Task::wakes_for`] says.
    pub(crate) async fn step(&mut self, run: RunOf) {
        if self.aside.contains(&run) {
            return;
        }
        let Ok(Some(Known { record, steps })) = self.known(&run).await else {
            return;
        };
        let steps = match steps {
            Some(steps) => steps,
            None => match self.steps(&run, &record).await {
                Some(steps) => steps,
                None => return,
            },
        };
        let Steps {
            graph,
            state,
            mut untaken,
        } = steps;
        let Some(next) = untaken.pop_front() else {
            let steps = Some(Steps {
                graph,
                state,
                untaken,
            });
            self.runs.put(run, Known { record, steps });
            return;
        };
        let revision = &record.run.revision;
        let Ok(step) = apply(&graph, revision, state.as_ref(), &next.occurrence, next.at) else {
            self.befall(&run, Befell::Aside(Case::Unapplied));
            return;
        };
        let after = record_after(
            &record,
            &graph,
            &next.occurrence,
            next.at,
            &step,
            &Seen::of(&record),
        );
        let Some(write) = StepWrite::new(next.number, &step.commands, &record, &after) else {
            self.befall(&run, Befell::Aside(Case::Unmade));
            return;
        };
        let kept = self.store.step(&run.0, &write).await;
        match kept {
            Ok(()) | Err(NotStepped::Unavailable) => self.wakes_for(&write),
            Err(
                NotStepped::NotNext
                | NotStepped::OtherRecord
                | NotStepped::Ended
                | NotStepped::Unreadable,
            ) => {}
        }
        if let Err(not_stepped) = kept {
            self.befall(&run, stepped(not_stepped));
            return;
        }
        self.waiters.written(&run.0, &run.1, after.number);
        self.wrote(&run.0, &write);
        if !after.run.status.has_ended() {
            let more = !untaken.is_empty();
            let steps = Some(Steps {
                graph,
                state: Some(step.state),
                untaken,
            });
            self.runs.put(
                run.clone(),
                Known {
                    record: after,
                    steps,
                },
            );
            if more {
                self.queue(run);
            }
        }
    }

    /// Tries each held `take` of `space` again where `write`, a step of a run of the space that the store kept, opened an attempt.
    fn wrote(&mut self, space: &Space, write: &StepWrite) {
        let opens = |written: &Write| match written {
            Write::Attempt(_) => true,
            Write::Timer { key: _, at: _ } => false,
        };
        if write.writes().iter().any(opens) {
            self.opened(space);
        }
    }

    /// Has the task wake for what `write` sets, a step that the store kept, or did not serve and may have kept: the next limit comes no later than the wait of each attempt that it opens, and the next timer no later than each timer that it sets.
    fn wakes_for(&mut self, write: &StepWrite) {
        for written in write.writes() {
            match written {
                Write::Attempt(attempt) => {
                    let waiting = FirstLimit::waiting(attempt).at;
                    self.next_limit = earliest(self.next_limit, Some(waiting));
                }
                Write::Timer { key: _, at } => {
                    self.next_timer = earliest(self.next_timer, Some(*at));
                }
            }
        }
    }

    /// Returns what the task holds of `run`, which it no longer holds until it is put back: where it holds nothing, the record that the store holds, read back. None where the run has ended or cannot be read, which is answered as [`Task::befall`] says.
    ///
    /// # Errors
    ///
    /// [`Unavailable`] where the store did not serve the read of the record, which is answered as [`Task::befall`] says too.
    pub(crate) async fn known(&mut self, run: &RunOf) -> Result<Option<Known>, Unavailable> {
        if let Some(known) = self.runs.pop(run) {
            return Ok(Some(known));
        }
        let parts = match self.store.parts(&run.0, &run.1, None).await {
            Ok(Some(parts)) => parts,
            Ok(None) => {
                self.befall(run, Befell::Gone);
                return Ok(None);
            }
            Err(not_read) => {
                self.befall(run, unread(not_read));
                return match not_read {
                    kept_runs::NotRead::Unavailable => Err(Unavailable),
                    kept_runs::NotRead::Unreadable => Ok(None),
                };
            }
        };
        match Record::from_parts(parts.number, &parts.parts) {
            Ok(record) if !record.run.status.has_ended() => Ok(Some(Known {
                record,
                steps: None,
            })),
            Ok(_) => {
                self.befall(run, Befell::Gone);
                Ok(None)
            }
            Err(_) => {
                self.befall(run, Befell::Aside(Case::NotARecord));
                Ok(None)
            }
        }
    }

    /// Returns what a step of `run`, whose record is `record`, needs beside it: its revision's checked graph, its occurrences, and the state that those that were taken give, each applied again (local §6). None where one cannot be read, which is answered as [`Task::befall`] says.
    async fn steps(&mut self, run: &RunOf, record: &Record) -> Option<Steps> {
        let (workflow, revision) = (&record.run.workflow, &record.run.revision);
        let graph = match (self.graphs)
            .graph(&*self.deployments, &run.0, workflow, revision)
            .await
        {
            Ok(graph) => graph,
            Err(not_checked) => {
                self.befall(run, unchecked(revision, not_checked));
                return None;
            }
        };
        let occurrences = match self.store.occurrences(&run.0, &run.1).await {
            Ok(occurrences) => occurrences,
            Err(not_read) => {
                self.befall(run, unread(not_read));
                return None;
            }
        };
        let taken = occurrences.taken;
        let mut state = None;
        let mut untaken = VecDeque::new();
        for recorded in occurrences.recorded {
            if taken.is_some_and(|taken| recorded.number <= taken) {
                let applied = apply(
                    &graph,
                    revision,
                    state.as_ref(),
                    &recorded.occurrence,
                    recorded.at,
                );
                let Ok(step) = applied else {
                    self.befall(run, Befell::Aside(Case::Unapplied));
                    return None;
                };
                state = Some(step.state);
            } else {
                untaken.push_back(recorded);
            }
        }
        Some(Steps {
            graph,
            state,
            untaken,
        })
    }
}
