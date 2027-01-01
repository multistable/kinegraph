// SPDX-License-Identifier: Apache-2.0
//! What a rehearsal answers for the work that a `run` asks for (scenario §2, §4): how an attempt at an effect's work settles, and what the work of a mounted process emits, by the node's stand-in, or by its kind's first example where the scenario gives none.

use graphs::{EngineErrorType, Example};
use machine::is_mounted;
use rehearsals::{Answer, StandIn};
use runs::{Attempt, Instant, Made, Occurrence, Settled, Settlement};

use super::emissions;
use crate::{Fault, Fitted};

/// What is owed for one command (scenario §4): each occurrence with the instant at which it is due, in the order in which it is owed.
pub(super) type Owed = Vec<(Instant, Occurrence)>;

/// Returns what is owed for `attempt`, which a step asked `run` for, as `fitted`'s scenario answers it (scenario §2, §4), or none where its node has neither a stand-in nor an example: of an effect, its settlement ([`settlement`]), at the instant from which the attempt may start; and of a mounted process, its emissions ([`emissions::owed`]). The job of a mounted process is handed to no one, so nothing settles it: it stays open until the firing closes.
///
/// # Errors
///
/// [`Fault::NoAnswer`], where the node's stand-in holds no answer for its work; and [`Fault::NotMade`], where [`Made::new`] refuses an `error` that the engine makes. The reader refuses a scenario that holds either (scenario §6, item 4), so no input is known to reach them.
pub(super) fn answered(fitted: &Fitted, attempt: &Attempt) -> Result<Option<Owed>, Fault> {
    let stand_in =
        (fitted.scenario.stand_ins.as_ref()).and_then(|stand_ins| stand_ins.get(&attempt.node));
    let example = example(fitted, attempt);
    if is_mounted(fitted.revision.graph(), attempt) {
        return emissions::owed(stand_in, example, attempt);
    }
    let settled = settlement(stand_in, example, attempt)?;
    Ok(settled.map(|settlement| {
        let key = attempt.key.clone();
        let settled = Occurrence::AttemptSettled { key, settlement };
        vec![(attempt.not_before, settled)]
    }))
}

/// Returns how `attempt` at an effect's work settles, as `stand_in` answers it, the stand-in of its node, or, with none, as `example` does, the first example of its kind's manifest; or none with neither (scenario §2).
///
/// Attempt 1 takes the stand-in's first answer, attempt 2 its second, and an attempt past the list's end its last; a stand-in that is one answer answers every attempt. With no stand-in, the example is the output of every attempt (manifest §4). An `error` of a type with which the engine or a runner fails an attempt ([`EngineErrorType::in_a_made_failure`]) settles it as a failure that the engine made, built by [`Made::new`], which the machine takes as it stands; any other as a failure that a worker gave, which the machine judges.
///
/// # Errors
///
/// As [`answered`]'s.
fn settlement(
    stand_in: Option<&StandIn>,
    example: Option<&Example>,
    attempt: &Attempt,
) -> Result<Option<Settled>, Fault> {
    let no_answer = || Fault::NoAnswer {
        node: attempt.node.clone(),
    };
    let answer = match stand_in {
        Some(StandIn::Answer(answer)) => answer,
        Some(StandIn::Attempts { attempts }) => {
            (usize::try_from(attempt.attempt.get().saturating_sub(1)).ok())
                .and_then(|index| attempts.get(index))
                .or_else(|| attempts.last())
                .ok_or_else(no_answer)?
        }
        Some(StandIn::Emits { emits: _ }) => return Err(no_answer()),
        None => {
            let output = example.map(|example| example.output.clone());
            return Ok(output.map(|output| Settled::Given(Settlement::Result(output))));
        }
    };
    settled(answer).map(Some)
}

/// Returns the first example of `attempt`'s kind's manifest, or none where it holds none (manifest §4).
fn example<'f>(fitted: &'f Fitted, attempt: &Attempt) -> Option<&'f Example> {
    (fitted.revision.graph().manifests().iter())
        .find(|manifest| *manifest.kind() == attempt.kind && *manifest.version() == attempt.version)
        .and_then(|manifest| manifest.examples().first())
}

/// Returns how an attempt that `answer` answers settles: with its output, or with its `error`, as a failure that the engine made where its type is one with which the engine or a runner fails an attempt, and else as one that a worker gave (scenario §2).
fn settled(answer: &Answer) -> Result<Settled, Fault> {
    match answer {
        Answer::Output { output } => Ok(Settled::Given(Settlement::Result(output.clone()))),
        Answer::Error { error } => {
            if EngineErrorType::of(&error.error.error_type)
                .is_some_and(EngineErrorType::in_a_made_failure)
            {
                Made::new(error.clone())
                    .map(Settled::Made)
                    .map_err(Fault::NotMade)
            } else {
                Ok(Settled::Given(Settlement::Failure(error.clone())))
            }
        }
    }
}
