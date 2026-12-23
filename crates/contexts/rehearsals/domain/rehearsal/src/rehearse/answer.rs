// SPDX-License-Identifier: Apache-2.0
//! What a rehearsal answers for an attempt at an effect's work (scenario §2): the node's stand-in, or its kind's first example where the scenario gives none.

use graphs::EngineErrorType;
use rehearsals::{Answer, StandIn};
use runs::{Attempt, Made, Settled, Settlement};

use crate::{Fault, Fitted};

/// Returns how `attempt` settles, as `fitted`'s scenario answers it (scenario §2), or none where its node has neither a stand-in nor an example.
///
/// Attempt 1 takes the stand-in's first answer, attempt 2 its second, and an attempt past the list's end its last; a stand-in that is one answer answers every attempt. With no stand-in, the first example of the kind's manifest is the output of every attempt (manifest §4). An `error` of a type with which the engine or a runner fails an attempt ([`EngineErrorType::in_a_made_failure`]) settles it as a failure that the engine made, built by [`Made::new`], which the machine takes as it stands; any other as a failure that a worker gave, which the machine judges.
///
/// # Errors
///
/// [`Fault::NoAnswer`], where the node's stand-in holds no answer for an attempt; and [`Fault::NotMade`], where [`Made::new`] refuses an `error` that the engine makes. The reader refuses a scenario that holds either (scenario §6, item 4), so no input is known to reach them.
pub(super) fn answered(fitted: &Fitted, attempt: &Attempt) -> Result<Option<Settled>, Fault> {
    let stand_in =
        (fitted.scenario.stand_ins.as_ref()).and_then(|stand_ins| stand_ins.get(&attempt.node));
    let answer = match stand_in {
        Some(StandIn::Answer(answer)) => answer,
        Some(StandIn::Attempts { attempts }) => {
            (usize::try_from(attempt.attempt.get().saturating_sub(1)).ok())
                .and_then(|index| attempts.get(index))
                .or_else(|| attempts.last())
                .ok_or_else(|| Fault::NoAnswer {
                    node: attempt.node.clone(),
                })?
        }
        Some(StandIn::Emits { emits: _ }) => {
            return Err(Fault::NoAnswer {
                node: attempt.node.clone(),
            });
        }
        None => {
            return Ok(
                example(fitted, attempt).map(|output| Settled::Given(Settlement::Result(output)))
            );
        }
    };
    settled(answer).map(Some)
}

/// Returns the output of the first example of `attempt`'s kind's manifest, or none where it holds none (manifest §4).
fn example(fitted: &Fitted, attempt: &Attempt) -> Option<serde_json::Value> {
    (fitted.revision.graph().manifests().iter())
        .find(|manifest| *manifest.kind() == attempt.kind && *manifest.version() == attempt.version)
        .and_then(|manifest| manifest.examples().first())
        .map(|example| example.output.clone())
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
