// SPDX-License-Identifier: Apache-2.0
//! A run's record against `docs/spec/record.md` §1 and §2, worked out after each step from the record before it: here, the number of the write that last changed each part; in [`run`], the run's own fields and what it waits for; in [`firings`], each firing with its instants, its work and its attempts; in [`hand_out`], the record after an attempt is handed out; in [`mounted`], the firing of a mounted process, whose attempt an emission ends; in [`tokens`], each token; in [`messages`], each message; and, in [`laws`], what every record of a generated run holds.

#[cfg(test)]
mod firings;
#[cfg(test)]
mod hand_out;
#[cfg(test)]
mod laws;
#[cfg(test)]
mod messages;
#[cfg(test)]
mod mounted;
#[cfg(test)]
mod run;
#[cfg(test)]
mod tokens;

use std::collections::{BTreeMap, BTreeSet};
use std::num::{NonZeroU32, NonZeroU64};
use std::time::Duration;

use check::Graph;
use graphs::{Name, WorkflowName};
use kinegraph_machine::{Seen, Step, job_key, record_after, record_at_start, root_tag};
use runs::record::{Attempt, Firing, Record, Worker};
use runs::{Instant, JobKey, Labels, Occurrence, RunId, Settlement, StartKey};
use serde_json::{Map, Value, json};
use validator::{Unmet, Validator};

use crate::settlements::{Again, refunds, settlement};
use crate::{attempt_settled, digest, now, started, step_at};

/// Returns the instant `hours` hours after [`now`].
pub(super) fn hour(hours: u64) -> Instant {
    now().later_by(Duration::from_hours(hours))
}

/// Returns the number `number` of a write.
pub(super) fn number(number: u64) -> NonZeroU64 {
    NonZeroU64::new(number).unwrap()
}

/// Returns what the runner saw of the run `r1` of the workflow `refunds`: started by `ana` with the key `order-42` and no label.
pub(super) fn seen() -> Seen {
    Seen {
        workflow: WorkflowName::written("refunds").unwrap(),
        key: StartKey::new("order-42".to_owned()),
        started_by: Some("ana".to_owned()),
        labels: Labels::default(),
    }
}

/// Returns the worker `w1` of the build `b1`, which the tests hand attempts out to.
pub(super) fn worker() -> Worker {
    Worker {
        name: "w1".to_owned(),
        build: "b1".to_owned(),
    }
}

/// Returns the worker `w2` of the build `b2`, a worker other than [`worker`].
pub(super) fn other_worker() -> Worker {
    Worker {
        name: "w2".to_owned(),
        build: "b2".to_owned(),
    }
}

/// Returns the key of the job of `node` under the root tag in the run `r1`.
pub(super) fn job(node: &str) -> JobKey {
    job_key(&RunId("r1".to_owned()), &Name(node.to_owned()), &root_tag())
}

/// Returns the record that the start `occurrence`, taken at `at`, writes of a run of the tests' revision, with what `seen` says; each run that the tests record begins with its start.
pub(super) fn at_start(occurrence: &Occurrence, at: Instant, seen: &Seen) -> Record {
    let Occurrence::Started(started) = occurrence else {
        panic!("a run begins with its start, not {occurrence:?}");
    };
    record_at_start(&digest(), started, at, seen)
}

/// Returns the steps that `occurrences` make of a run of `graph`, the first recorded at [`now`] and each an hour after the one before it, each with the record after it, worked out with what `seen` says from the record before it, the first from the record that the start wrote ([`at_start`]).
pub(super) fn recorded(
    graph: &Graph,
    occurrences: &[Occurrence],
    seen: &Seen,
) -> Vec<(Step, Record)> {
    let mut state = None;
    let mut record = at_start(occurrences.first().unwrap(), hour(0), seen);
    let mut written = Vec::new();
    for (hours, occurrence) in (0..).zip(occurrences) {
        let at = hour(hours);
        let step = step_at(graph, state.as_ref(), occurrence, at).unwrap();
        let after = record_after(&record, graph, occurrence, at, &step, seen);
        state = Some(step.state.clone());
        record = after.clone();
        written.push((step, after));
    }
    written
}

/// Returns the records alone of what [`recorded`] gives.
pub(super) fn records(graph: &Graph, occurrences: &[Occurrence], seen: &Seen) -> Vec<Record> {
    (recorded(graph, occurrences, seen).into_iter())
        .map(|(_, record)| record)
        .collect()
}

/// Returns the firing of `node` under the root tag in `record`.
pub(super) fn firing<'r>(record: &'r Record, node: &str) -> &'r Firing {
    record.firing(&Name(node.to_owned()), &root_tag()).unwrap()
}

/// Returns the ports named `names`.
pub(super) fn ports(names: &[&str]) -> BTreeSet<Name> {
    names.iter().map(|name| Name((*name).to_owned())).collect()
}

/// Returns the configuration of [`refunds`]' `refund` as it is resolved.
pub(super) fn configuration() -> Map<String, Value> {
    json!({"order_id": "o1"}).as_object().cloned().unwrap()
}

/// Returns the attempt numbered `number`, ready at `ready_at` and not handed out, ended at `ended_at` where it has, with `failure` where it failed.
pub(super) fn attempt(
    number: u32,
    ready_at: Instant,
    ended_at: Option<Instant>,
    failure: Option<runs::Failure>,
) -> Attempt {
    Attempt {
        attempt: NonZeroU32::new(number).unwrap(),
        worker: None,
        ready_at,
        handed_out_at: None,
        ended_at,
        failure,
    }
}

/// Returns the failure of `settlement`, where it is one.
pub(super) fn failure_of(settlement: &Settlement) -> Option<runs::Failure> {
    match settlement {
        Settlement::Result(_) => None,
        Settlement::Failure(failure) => Some(failure.clone()),
    }
}

/// The schema of a record's parts that the crate publishes.
const SCHEMA: &str = include_str!("../../../../../../../../contracts/schemas/record.v1.json");

/// The definitions `Run`, `Firing`, `Token` and `Message` of [`SCHEMA`], each read alone by the validator.
pub(super) struct Definitions {
    run: Validator,
    firing: Validator,
    token: Validator,
    message: Validator,
}

impl Definitions {
    /// Returns the four definitions of the published schema.
    pub(super) fn published() -> Self {
        let schema: Value = serde_json::from_str(SCHEMA).unwrap();
        let definition = |name: &str| {
            Validator::new(&json!({
                "$schema": schema["$schema"],
                "$defs": schema["$defs"],
                "$ref": format!("#/$defs/{name}"),
            }))
            .unwrap()
        };
        Self {
            run: definition("Run"),
            firing: definition("Firing"),
            token: definition("Token"),
            message: definition("Message"),
        }
    }

    /// Returns every keyword that a part of `record` does not meet, written as JSON and validated against its definition: the run's own fields, then each firing, then each token, then each message; none where every part passes.
    pub(super) fn unmet(&self, record: &Record) -> Vec<Unmet> {
        let unmet = |validator: &Validator, part: Value| validator.unmet(&part);
        let mut found = unmet(&self.run, serde_json::to_value(&record.run).unwrap());
        for part in &record.firings {
            found.extend(unmet(&self.firing, serde_json::to_value(part).unwrap()));
        }
        for part in &record.tokens {
            found.extend(unmet(&self.token, serde_json::to_value(part).unwrap()));
        }
        for part in &record.messages {
            found.extend(unmet(&self.message, serde_json::to_value(part).unwrap()));
        }
        found
    }
}

/// A part that a step changed is written at the record's next number, and each other keeps the number that it had (record §1, §7).
///
/// Scenario: a run of `refunding` starts at 09:30; at 10:30 attempt 1 of `refund` settles with `shop.busy`, which may be tried again, and the step asks for attempt 2.
///
/// Expected behavior:
/// - after the run's first step, the record's number is 2, one past the record that the start wrote, and every part is changed at 2;
/// - after the settlement, the number is 3: `refund`, whose attempt 1 ended and whose attempt 2 was added, is changed at 3, and the run's own fields, `start`, `after` and `start`'s token are still changed at 2.
#[test]
fn a_part_that_a_step_changed_has_the_record_s_next_number() {
    let graph = refunds(&json!({}));
    let written = records(
        &graph,
        &[
            started("start", json!({})),
            attempt_settled(
                "refund",
                1,
                settlement("shop.busy", &Value::Null, Again::May),
            ),
        ],
        &seen(),
    );
    let changed = |record: &Record| -> BTreeMap<String, u64> {
        let mut changed: BTreeMap<String, u64> = (record.firings.iter())
            .map(|firing| (firing.node.0.clone(), firing.changed.get()))
            .collect();
        changed.insert("run".to_owned(), record.run.changed.get());
        for token in &record.tokens {
            changed.insert(token.id.0.clone(), token.changed.get());
        }
        changed
    };
    let at = |numbers: [u64; 5]| -> BTreeMap<String, u64> {
        [
            "run",
            "start",
            "refund",
            "after",
            r#"[["start",[]],"main"]"#,
        ]
        .into_iter()
        .map(str::to_owned)
        .zip(numbers)
        .collect()
    };
    assert_eq!(written[0].number.get(), 2);
    assert_eq!(changed(&written[0]), at([2, 2, 2, 2, 2]));
    assert_eq!(written[1].number.get(), 3);
    assert_eq!(changed(&written[1]), at([2, 2, 3, 2, 2]));
}
