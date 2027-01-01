// SPDX-License-Identifier: Apache-2.0
//! The runners' suite run over the rehearsal (foundations §3, L13): a driver that writes each of the suite's cases as a scenario, its settlements as its stand-ins' answers, and gives what the rehearsal made of it. No run of the suite is handed a message.

use std::future::{Future, ready};

use at_once::at_once;
use kinegraph_rehearsal::{Beside, fit, read, rehearse_steps};
use kinegraph_rehearsals::Rehearsed;
use runner::{Case, Driver, Ran, Unfinished, suite};
use serde_json::{Map, Value, json};

use crate::answer;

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
            arrivals: _,
            record,
            differences: _,
        } => Ok(Ran {
            run: record.run.run.clone(),
            record,
            replies: Vec::new(),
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
            arrivals: _,
            differences: _,
        }
        | Rehearsed::Waiting {
            scenario: _,
            arrivals: _,
            record: _,
            differences: _,
        }
        | Rehearsed::Unanswered {
            scenario: _,
            node: _,
            arrivals: _,
            record: _,
            differences: _,
        } => Err(Unfinished),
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
