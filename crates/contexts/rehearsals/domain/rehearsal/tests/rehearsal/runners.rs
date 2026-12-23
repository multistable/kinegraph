// SPDX-License-Identifier: Apache-2.0
//! The runners' suite run over the rehearsal (foundations §3, L13): a driver that writes each of the suite's cases as a scenario, its settlements as its stand-ins' answers, and gives what the rehearsal made of it.

use std::future::{Future, ready};

use at_once::at_once;
use kinegraph_rehearsal::{Beside, fit, read, rehearse_steps};
use kinegraph_rehearsals::Rehearsed;
use kinegraph_runs::{RunId, Settled, Settlement};
use runner::{Case, Driver, Ran, Unfinished, suite};
use serde_json::{Map, Value, json};

/// The id of the run that is rehearsed (scenario §1).
const REHEARSAL: &str = "rehearsal";

/// A driver over the rehearsal: each case is rehearsed as a scenario of its document, beside a lock file of its manifests.
struct Rehearsal;

impl Driver for Rehearsal {
    fn drive(&self, case: &Case) -> impl Future<Output = Result<Ran, Unfinished>> {
        ready(rehearsed(case))
    }
}

/// Returns what the rehearsal of `case` gives the suite: the record of a run that ended, and the commands of each step that the rehearsal made, in order; or [`Unfinished`], where the scenario is not read, does not fit, is not rehearsed, or stops other than as `ended`.
fn rehearsed(case: &Case) -> Result<Ran, Unfinished> {
    let manifests: Vec<Value> = (case.manifests.iter())
        .map(|manifest| serde_json::from_str(manifest).map_err(|_| Unfinished))
        .collect::<Result<_, _>>()?;
    let lock_file = json!({"lock": 1, "kinds": manifests}).to_string();
    let stand_ins: Map<String, Value> = (case.settlements.iter())
        .map(|(node, settlements)| {
            let attempts: Vec<Value> = settlements.iter().map(answer).collect();
            (node.0.clone(), json!({"attempts": attempts}))
        })
        .collect();
    let scenario = json!({
        "scenario": 1,
        "name": case.name,
        "document": "case.json",
        "event": case.event,
        "stand_ins": stand_ins
    });
    let fitted = read(&scenario.to_string())
        .and_then(|read| {
            fit(
                read,
                Beside {
                    document: Some(case.document),
                    lock_file: Some(&lock_file),
                },
            )
        })
        .map_err(|_| Unfinished)?;
    let steps = rehearse_steps(&fitted).map_err(|_| Unfinished)?;
    match steps.rehearsed {
        Rehearsed::Ended {
            scenario: _,
            record,
            differences: _,
        } => Ok(Ran {
            run: RunId(REHEARSAL.to_owned()),
            record,
            commands: Some(
                steps
                    .made
                    .into_iter()
                    .flat_map(|made| made.commands)
                    .collect(),
            ),
        }),
        Rehearsed::Refused {
            scenario: _,
            refusal: _,
            differences: _,
        }
        | Rehearsed::Unanswered {
            scenario: _,
            node: _,
            record: _,
            differences: _,
        } => Err(Unfinished),
    }
}

/// Returns the stand-in's answer that settles an attempt as `settled` does (scenario §2): its output where it succeeded, and its failure as its `error` where it failed, one that the engine made among them, which the rehearsal takes as made by its type.
pub(crate) fn answer(settled: &Settled) -> Value {
    match settled {
        Settled::Given(Settlement::Result(output)) => json!({"output": output}),
        Settled::Given(Settlement::Failure(failure)) => json!({"error": failure}),
        Settled::Made(made) => json!({"error": made}),
    }
}

/// The rehearsal passes the runners' suite: each case's run ends with the observations that it says, and asks for its commands in their order.
///
/// Scenario: the suite's cases, of the thin workflow and of two waits, each written as a scenario whose stand-ins answer as the case settles, and rehearsed.
///
/// Expected behavior:
/// - the suite passes, at both of its clauses.
#[test]
fn the_rehearsal_passes_the_runners_suite() {
    assert_eq!(at_once(suite(&Rehearsal)), Some(Ok(())));
}
