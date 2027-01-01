// SPDX-License-Identifier: Apache-2.0
//! What the task holds of a run, read back from the store where it holds none, and a step of a run (local §2, §3).

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use access::Space;
use check::Graph;
use kept_deployments::KeptDeployments;
use kept_live_runs::{FirstLimit, KeptLiveRuns, NotStepped, Recorded, StepWrite, Write};
use kept_runs::KeptRuns;
use machine::{Seen, apply, record_after};
use runner::{Clock, Unavailable};
use runs::record::Record;
use runs::{Instant, MessageReply, State};

use crate::refused::{Befell, Case, stepped, unchecked, unread};
use crate::task::{RunOf, Task, earliest};

/// How long after a run's start its first step may be kept before the server says that it was late: a minute, past which whoever started it no longer takes it for one that goes on at once.
const LATE: Duration = Duration::from_mins(1);

/// Returns the whole seconds from `started`, the instant of a run's start, to `now`, at which its first step was kept, where they are more than [`LATE`]; none where the step was not late.
fn late(started: Instant, now: Instant) -> Option<u64> {
    (now > started.later_by(LATE))
        .then(|| (now.unix_milliseconds()).saturating_sub(started.unix_milliseconds()) / 1_000)
}

/// Returns whether `written`, what a step wrote, is an occurrence that the step recorded itself.
const fn records(written: &Write) -> bool {
    match written {
        Write::NoRunner(_) => true,
        Write::Attempt(_) | Write::Timer { key: _, at: _ } => false,
    }
}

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
    /// Makes one step of `run`, of the first occurrence recorded for it and not taken, and puts the run at the back of the queue where another is still to be taken, one that the step records itself among them: where it asks for the work of a mounted process, it records at the clock's instant that the attempt has no runner ([`StepWrite::with_no_runner`]). Before the step is made, each message of the run that waits and that another server over the store took is answered as unavailable. Where the step is kept, the held `read`s of the run are told of its record's number, the message that the step took is answered with what the machine made of it, and, where the step ended the run, each other message of it that waits as `run_ended`; and each held `take` of its space is tried again where it opened an attempt. Where it is kept, and where the store does not serve it and may have kept it, the task wakes for the limits and the timers that it sets, as [`Task::wakes_for`] says. Where the step is the run's first and [`late`], the server says so at `warn` where the store answers that it kept it; where the store kept it and that answer is lost, that is not said, then or once the run is read again, whose state is then past its first step.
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
        self.messages.taken_elsewhere(&run, &untaken);
        let Some(next) = untaken.pop_front() else {
            self.goes_on(run, record, graph, state, untaken);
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
        let write = write.with_no_runner(&graph, self.clock.now());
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
        if state.is_none()
            && let Some(seconds) = late(next.at, self.clock.now())
        {
            log::warn!(
                "the run {} of the space {} took its first step {seconds} seconds after its start",
                run.1.0,
                run.0.as_str()
            );
        }
        self.messages.taken(&run, next.number, step.message);
        if after.run.status.has_ended() {
            self.messages.answer(&run, &Ok(MessageReply::RunEnded));
            return;
        }
        if write.writes().iter().any(records) {
            // The store numbers what the step recorded, so the run's next step reads it back with the rest.
            let (record, steps) = (after, None);
            self.runs.put(run.clone(), Known { record, steps });
            self.queue(run);
        } else {
            self.goes_on(run, after, graph, Some(step.state), untaken);
        }
    }

    /// Holds what the next step of `run`, a live run, needs, and puts the run at the back of the queue where an occurrence of `untaken` is to be taken.
    fn goes_on(
        &mut self,
        run: RunOf,
        record: Record,
        graph: Arc<Graph>,
        state: Option<State>,
        untaken: VecDeque<Recorded>,
    ) {
        let more = !untaken.is_empty();
        let steps = Some(Steps {
            graph,
            state,
            untaken,
        });
        self.runs.put(run.clone(), Known { record, steps });
        if more {
            self.queue(run);
        }
    }

    /// Tries each held `take` of `space` again where `write`, a step of a run of the space that the store kept, opened an attempt.
    fn wrote(&mut self, space: &Space, write: &StepWrite) {
        let opens = |written: &Write| match written {
            Write::Attempt(_) => true,
            Write::NoRunner(_) | Write::Timer { key: _, at: _ } => false,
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
                // The run's next step takes what it records, and nothing waits for it.
                Write::NoRunner(_) => {}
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

#[cfg(test)]
mod tests {
    use super::late;

    /// A run's first step is late where it was kept more than a minute after the run's start, and is said with the whole seconds between the two.
    ///
    /// Scenario: a run started at 09:30:00.5, and its first step was kept at that instant; a minute later; a minute and a nanosecond later; two minutes and three quarters of a second later; and a second before, as a server's clock that went back gives it.
    ///
    /// Expected behavior:
    /// - the first two are not late, and neither is the last;
    /// - the third is late by 60 seconds, and the fourth by 120.
    #[test]
    fn a_first_step_is_late_past_a_minute_after_the_start_and_not_at_it() {
        let at = |text: &str| text.parse().unwrap();
        let started = at("2026-12-21T09:30:00.5Z");

        let judged = [
            "2026-12-21T09:30:00.5Z",
            "2026-12-21T09:31:00.5Z",
            "2026-12-21T09:31:00.500000001Z",
            "2026-12-21T09:32:01.25Z",
            "2026-12-21T09:29:59.5Z",
        ]
        .map(|now| late(started, at(now)));

        assert_eq!(judged, [None, None, Some(60), Some(120), None]);
    }
}
