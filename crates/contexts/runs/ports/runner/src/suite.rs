// SPDX-License-Identifier: Apache-2.0
//! The suite that each runner's tests run (foundations §3, L13): each of [`cases`] run whole through the runner by a [`Driver`], and held to three clauses, the observations of the run, the order of its commands and the answers of its messages. A run of [`cases`] is handed no message; [`message_suite`] runs [`message_cases`] in the same way, each of whose runs is handed one or more, for a runner that takes messages.
//!
//! What is compared is what foundations §3 lists, of what this build makes: the run's final status, its error type and its output; each firing's node, tag, phase with the error type of one that failed, active ports and payload, which is what the firing was given (its `config`, record §2.2), after secrets are withheld; each token's node, port, tag and payload, which is what its firing emitted, or the message that made it held; each message's verdict, as the record and as the answer to whoever sent it give it; and the commands with their keys, in order. No case holds a receipt, since this build gives none; they join with the first case that has one. Times and the wording of an error are not compared.
//!
//! An id made at random is replaced by the order in which it was first seen. The one that this build makes is the run's own id, which the machine writes first in each key of a command (machine §4): it is written `1` there, so two runs whose ids differ are compared as one. A rehearsal names its run `rehearsal` (scenario §1), and that id is replaced as any run's is.
//!
//! Of an arrival that comes twice (L4), the suite holds a message's, by the case `message_sent_twice`. It holds no clause of R2, a write lost at each step (record §8): the local runner writes a run's record in its step's transaction (local §3), the rehearsal writes none through a store, and the Temporal runner's writes are activities, which can be lost and made again, so its own tests hold the clause for it, in `processes/runner-temporal`, by `each_write_whose_first_try_is_lost_is_made_again`.

mod case;
mod cases;
mod observed;

use std::future::Future;

use runs::record::Record;
use runs::{Command, MessageReply, RunId};

pub use case::{Case, Place, Sending, graph_of};
pub use cases::{case, cases, message_cases};
pub use observed::{
    CommandSeen, FiringSeen, MessageSeen, Observed, PhaseSeen, RunSeen, TokenSeen, observed,
};

/// A clause of the suite, in the order in which [`suite`] holds a runner to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    /// Each case's run ends as the case says, with the firings, the tokens and the messages with their verdicts that it says: the observations of foundations §3 that its record holds.
    Observations,
    /// Each case's run asks for the commands that the case says, with their keys, in their order: the commands of each step in the order of machine §6, and the steps in the order of the occurrences that they took (foundations §2.4). It compares the commands' keys and their order, and no time: neither the instant of a timer nor the one before which an attempt must not start. Each runner's own tests hold that it keeps to the two: the local runner's, `processes/runner-local/tests/runner-local/wakes.rs` of both, and its stores', of the suite of `ports/kept-live-runs`, the clause `FiredOnce` of a timer and `Ready` of an attempt; the Temporal runner's, `processes/runner-temporal/tests/runner-temporal/history.rs` of both; and the rehearsal's, `rehearse/stops.rs` of a timer and `rehearse/answers.rs` of an attempt. A driver that shows no commands does not pass it.
    Order,
    /// Each message of the case is answered with the verdict that the case says, in the order in which the run was handed them: what the record says of each, and `run_ended` of one of which it says nothing (foundations §2.5).
    Answers,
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

/// What runs one case on a runner from its start to its end, in the runner's own tests: it gives the case's document and manifests to the runner as its host would, starts the run with the case's event, settles each attempt as [`Case::settlement`] says, hands the run each message of the case at its place ([`Case::sent_at`]), lets each timer fire at its instant, and gives what it saw once the run has ended.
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
    /// What the runner answered each message of the case with, in the order in which the run was handed them.
    pub replies: Vec<MessageReply>,
    /// Every command that the run's steps asked for, in their order; none where the driver cannot show them.
    pub commands: Option<Vec<Command>>,
}

/// Why a driver did not run a case to its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unfinished;

/// Runs each of [`cases`] through `driver`, then holds the runs to [`Clause::Observations`], then to [`Clause::Order`] and then to [`Clause::Answers`], the cases in their order, and returns why it does not pass at the first case where it does not.
///
/// # Errors
///
/// [`Broken::Unfinished`] at the first case that the driver does not run to its end; else [`Broken::Unequal`] at the first case whose observations are not the case's, at the first clause that they break, and [`Broken::NotShown`] at the first case of [`Clause::Order`] where the driver shows no commands.
pub async fn suite(driver: &impl Driver) -> Result<(), Broken> {
    held(driver, cases()).await
}

/// Runs each of [`message_cases`] through `driver`, and holds the runs as [`suite`] does those of [`cases`].
///
/// # Errors
///
/// As [`suite`]'s.
pub async fn message_suite(driver: &impl Driver) -> Result<(), Broken> {
    held(driver, message_cases()).await
}

/// Runs each of `cases` through `driver`, and holds the runs to each [`Clause`], as [`suite`] says.
async fn held(driver: &impl Driver, cases: Vec<Case>) -> Result<(), Broken> {
    let mut seen = Vec::new();
    for case in cases {
        let ran = (driver.drive(&case).await)
            .map_err(|Unfinished| Broken::Unfinished { case: case.name })?;
        let observations = observed(&ran);
        seen.push((case, observations));
    }
    let unequal = |clause, case: &Case| {
        Err(Broken::Unequal {
            clause,
            case: case.name,
        })
    };
    for (case, observations) in &seen {
        let expected = &case.expected;
        if (
            &observations.run,
            &observations.firings,
            &observations.tokens,
            &observations.messages,
        ) != (
            &expected.run,
            &expected.firings,
            &expected.tokens,
            &expected.messages,
        ) {
            return unequal(Clause::Observations, case);
        }
    }
    for (case, observations) in &seen {
        let Some(commands) = &observations.commands else {
            return Err(Broken::NotShown { case: case.name });
        };
        if Some(commands) != case.expected.commands.as_ref() {
            return unequal(Clause::Order, case);
        }
    }
    for (case, observations) in &seen {
        if observations.replies != case.expected.replies {
            return unequal(Clause::Answers, case);
        }
    }
    Ok(())
}
