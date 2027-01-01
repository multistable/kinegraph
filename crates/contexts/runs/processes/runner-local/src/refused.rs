// SPDX-License-Identifier: Apache-2.0
//! What befalls a run where the store refuses a write of it or does not serve a call, or where a step of it cannot be made (local §7), and how the task answers each.

use deploying::NotChecked;
use graphs::Digest;
use kept_live_runs::NotStepped;
use kept_runs::NotRead;
use runner::{Clock, NotAnswered};
use starting::not_given;

use crate::task::{RunOf, Task};

/// What befalls a run, by what the store, the map of checked graphs or the machine answered of it. In each, the task drops what it held of the run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Befell {
    /// The run has ended, or the store keeps no run of its id: it is dropped.
    Gone,
    /// The store holds another record of the run than the one that the step was made from, or the step's occurrence is not the next to take: the run is read again, at the back of the queue.
    Behind,
    /// The store, or what keeps the deployments, did not serve the call, which, where it is a write, may have been kept: the run is read again at most [`TRIED_AGAIN`](crate::TRIED_AGAIN) later, which is said once for each such wait.
    Unavailable,
    /// A step of the run cannot be made, for the case given (local §7): the run is set aside.
    Aside(Case),
}

/// Why a step of a run cannot be made (local §7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Case {
    /// The store cannot read back what it holds of the run.
    Unreadable,
    /// The run's record holds a part that this build cannot read, or is not one run's.
    NotARecord,
    /// The run's record does not hold, as waiting to be handed out, an attempt that the store keeps as ready.
    NotItsAttempts,
    /// The graph of the run's revision is not given, for the cause that `not_checked` holds, which [`unchecked`] puts here only where no later try mends it: no revision of the run's workflow is kept under its digest; what keeps the deployments cannot read back what it holds of it, or the texts kept under its digest are not the revision that they were kept as; or this build's check refuses it.
    NotGiven {
        /// The revision's digest.
        revision: Digest,
        /// Why its graph is not given: never [`NotChecked::Unavailable`], which [`unchecked`] answers otherwise, though the type holds it.
        not_checked: NotChecked,
    },
    /// The machine refuses an occurrence of the run.
    Unapplied,
    /// The step's write cannot be made from the run's records before and after it.
    Unmade,
}

impl Case {
    /// Returns what the server's line says of the case, which names nothing that the run holds (security §4).
    fn said(&self) -> String {
        match self {
            Self::Unreadable => "the store cannot read back what it holds of the run".to_owned(),
            Self::NotARecord => "its record holds a part that this build cannot read".to_owned(),
            Self::NotItsAttempts => {
                "its record does not agree with the attempts that the store keeps of it".to_owned()
            }
            Self::NotGiven {
                revision,
                not_checked,
            } => not_given(revision, not_checked),
            Self::Unapplied => "the machine refuses its occurrence".to_owned(),
            Self::Unmade => "its step's write cannot be made from its two records".to_owned(),
        }
    }
}

impl<S, D, C: Clock> Task<S, D, C> {
    /// Answers what befell `run`, as [`Befell`] says of each case, and drops what the task held of it. Each message of the run that waits for its step is answered: unreadable where the run is set aside; unavailable where it is read again, since what the store holds of it is then not known, and what is recorded of the message is taken once it is read again; and unavailable where the run is gone, since another server over the store then ended it, as a step of this task that ends a run answers each message that waits, and may have taken the message before. A run that was not served is said so at `warn` as it comes to wait to be read again, and what is not served of it while it waits says nothing more. A run that is set aside is said so once, at `error`, as it is set aside: what befalls it again says nothing more.
    pub(crate) fn befall(&mut self, run: &RunOf, befell: Befell) {
        self.runs.pop(run);
        let not_answered = match befell {
            Befell::Gone | Befell::Behind | Befell::Unavailable => NotAnswered::Unavailable,
            Befell::Aside(_) => NotAnswered::Unreadable,
        };
        self.messages.answer(run, &Err(not_answered));
        match befell {
            Befell::Gone => {}
            Befell::Behind => self.queue(run.clone()),
            Befell::Unavailable => {
                if self.again.insert(run.clone()) {
                    log::warn!(
                        "the store, or what keeps the deployments, did not serve a call for the run {} of the space {}: the run is read again",
                        run.1.0,
                        run.0.as_str()
                    );
                }
                self.try_again_later();
            }
            Befell::Aside(case) => {
                if self.aside.insert(run.clone()) {
                    log::error!(
                        "the run {} of the space {} is set aside until a server starts: {}",
                        run.1.0,
                        run.0.as_str(),
                        case.said()
                    );
                }
            }
        }
    }
}

/// Returns what befalls a run whose step the store refuses with `not_stepped`.
pub(crate) const fn stepped(not_stepped: NotStepped) -> Befell {
    match not_stepped {
        NotStepped::Ended => Befell::Gone,
        NotStepped::NotNext | NotStepped::OtherRecord => Befell::Behind,
        NotStepped::Unavailable => Befell::Unavailable,
        NotStepped::Unreadable => Befell::Aside(Case::Unreadable),
    }
}

/// Returns what befalls a run of which the store does not read back its record, or what it keeps of a live run, with `not_read`.
pub(crate) const fn unread(not_read: NotRead) -> Befell {
    match not_read {
        NotRead::Unavailable => Befell::Unavailable,
        NotRead::Unreadable => Befell::Aside(Case::Unreadable),
    }
}

/// Returns what befalls a run whose revision, `revision`, the map of checked graphs does not give, with `not_checked`.
pub(crate) fn unchecked(revision: &Digest, not_checked: NotChecked) -> Befell {
    match not_checked {
        NotChecked::Unavailable => Befell::Unavailable,
        NotChecked::NotFound | NotChecked::Unreadable | NotChecked::Refused(_) => {
            Befell::Aside(Case::NotGiven {
                revision: revision.clone(),
                not_checked,
            })
        }
    }
}
