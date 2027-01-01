// SPDX-License-Identifier: Apache-2.0
//! The suite that each runner's tests run (foundations §3, L13): each of [`cases`] run whole through the runner by a [`Driver`], and held to two clauses, the observations of the run and the order of its commands.
//!
//! What is compared is what foundations §3 lists, of what this build makes: the run's final status, its error type and its output; each firing's node, tag, phase with the error type of one that failed, active ports and payload, which is what the firing was given (its `config`, record §2.2), after secrets are withheld; each token's node, port, tag and payload, which is what its firing emitted; and the commands with their keys, in order. No case holds a message, its verdict or a receipt, since no door of this build hands a server a message; they join with the first case that has one. Times and the wording of an error are not compared.
//!
//! An id made at random is replaced by the order in which it was first seen. The one that this build makes is the run's own id, which the machine writes first in each key of a command (machine §4): it is written `1` there, so two runs whose ids differ are compared as one. A rehearsal names its run `rehearsal` (scenario §1), and that id is replaced as any run's is.
//!
//! The suite holds no clause of a duplicate. L4 is of an arrival, and no case holds one; the clause comes with the first case whose arrival each runner can be given twice. Nor does it hold R2's clause, a write lost at each step (record §8): the local runner writes a run's record in its step's transaction (local §3), the rehearsal writes none through a store, and the Temporal runner's writes are activities, which can be lost and made again, so its own tests hold the clause for it, in `processes/runner-temporal`, by `each_write_whose_first_try_is_lost_is_made_again`.

mod case;
mod cases;
mod observed;

use std::future::Future;

use runs::record::Record;
use runs::{Command, RunId};

pub use case::{Case, graph_of};
pub use cases::{case, cases};
pub use observed::{CommandSeen, FiringSeen, Observed, PhaseSeen, RunSeen, TokenSeen, observed};

/// A clause of the suite, in the order in which [`suite`] holds a runner to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    /// Each case's run ends as the case says, with the firings and the tokens that it says: the first three observations of foundations §3.
    Observations,
    /// Each case's run asks for the commands that the case says, with their keys, in their order: the commands of each step in the order of machine §6, and the steps in the order of the occurrences that they took (foundations §2.4), each timer's at its instant and each attempt's once it may start. A driver that shows no commands does not pass it.
    Order,
}

/// Why [`suite`] does not pass, at the first case where it does not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Broken {
    /// The driver did not run the case to its end.
    Unfinished {
        /// The case's name.
        case: &'static str,
    },
    /// The run's observations are not equal to the case's, at the clause.
    Unequal {
        /// The clause that the run breaks.
        clause: Clause,
        /// The case's name.
        case: &'static str,
    },
    /// The driver showed no commands, so [`Clause::Order`] cannot be judged, and it is not passed in silence.
    NotShown {
        /// The case's name.
        case: &'static str,
    },
}

/// What runs one case on a runner from its start to its end, in the runner's own tests: it gives the case's document and manifests to the runner as its host would, starts the run with the case's event, settles each attempt as [`Case::settlement`] says, lets each timer fire at its instant, and gives what it saw once the run has ended.
pub trait Driver {
    /// Runs `case` on the runner to its end, and returns what was seen of the run.
    ///
    /// # Errors
    ///
    /// [`Unfinished`] where the run did not end: the runner refused or failed a call, or asked for what the case does not settle.
    fn drive(&self, case: &Case) -> impl Future<Output = Result<Ran, Unfinished>>;
}

/// What a driver saw of a run that ended.
#[derive(Clone, Debug, PartialEq)]
pub struct Ran {
    /// The run's id, as the runner made it or was given it.
    pub run: RunId,
    /// The run's record once it had ended.
    pub record: Record,
    /// Every command that the run's steps asked for, in their order; none where the driver cannot show them.
    pub commands: Option<Vec<Command>>,
}

/// Why a driver did not run a case to its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unfinished;

/// Runs each of [`cases`] through `driver`, then holds the runs to [`Clause::Observations`] and then to [`Clause::Order`], the cases in their order, and returns why it does not pass at the first case where it does not.
///
/// # Errors
///
/// [`Broken::Unfinished`] at the first case that the driver does not run to its end; else [`Broken::Unequal`] at the first case whose observations are not the case's, at the first clause that they break, and [`Broken::NotShown`] at the first case of [`Clause::Order`] where the driver shows no commands.
pub async fn suite(driver: &impl Driver) -> Result<(), Broken> {
    let mut seen = Vec::new();
    for case in cases() {
        let ran = (driver.drive(&case).await)
            .map_err(|Unfinished| Broken::Unfinished { case: case.name })?;
        let observations = observed(&ran);
        seen.push((case, observations));
    }
    for (case, observations) in &seen {
        let expected = &case.expected;
        if (
            &observations.run,
            &observations.firings,
            &observations.tokens,
        ) != (&expected.run, &expected.firings, &expected.tokens)
        {
            return Err(Broken::Unequal {
                clause: Clause::Observations,
                case: case.name,
            });
        }
    }
    for (case, observations) in &seen {
        let Some(commands) = &observations.commands else {
            return Err(Broken::NotShown { case: case.name });
        };
        if Some(commands) != case.expected.commands.as_ref() {
            return Err(Broken::Unequal {
                clause: Clause::Order,
                case: case.name,
            });
        }
    }
    Ok(())
}
