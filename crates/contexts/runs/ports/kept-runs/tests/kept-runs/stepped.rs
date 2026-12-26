// SPDX-License-Identifier: Apache-2.0
//! A run of the runners' thin workflow, started and stepped once, and records made from its records, which the tests of this port and of `kept-live-runs` make their writes of.

use std::num::NonZeroU64;

use check::Graph;
use machine::{Seen, Step, apply, judge_start, record_after, record_at_start};
use runs::record::{Record, Status};
use runs::{Instant, Labels, Occurrence, RunId};

/// The instant at which each run of these tests starts, and at which its first step is made.
pub(crate) fn at() -> Instant {
    "2026-12-23T09:00:00Z".parse().unwrap()
}

/// Returns the graph of the runners' thin workflow.
pub(crate) fn thin() -> Graph {
    let case = (runner::cases().into_iter())
        .find(|case| case.name == "thin_big")
        .unwrap();
    case.graph().unwrap()
}

/// A run of the thin workflow of an order of 500 cents, as its start wrote its record, and as its first step left it.
pub(crate) struct FirstStep {
    /// The record that the start wrote, numbered 1.
    pub(crate) before: Record,
    /// The record after the first step, numbered 2, whose job `refund` is open.
    pub(crate) after: Record,
    /// The first step.
    pub(crate) step: Step,
}

/// Returns the run `run` of `graph`, started and stepped once at [`at`].
pub(crate) fn first_step(graph: &Graph, run: &str) -> FirstStep {
    let event = serde_json::json!({"order_id": "o1", "cents": 500});
    let started = judge_start(
        graph,
        RunId(run.to_owned()),
        "shop".parse().unwrap(),
        None,
        event,
    )
    .unwrap();
    let before = record_at_start(graph.digest(), &started, at(), &seen(graph));
    let started = Occurrence::Started(started);
    let step = apply(graph, graph.digest(), None, &started, at()).unwrap();
    let after = record_after(&before, graph, &started, at(), &step, &seen(graph));
    FirstStep {
        before,
        after,
        step,
    }
}

/// Returns what a runner saw of a run of `graph` that it started with no key.
pub(crate) fn seen(graph: &Graph) -> Seen {
    Seen {
        workflow: graph.name().clone(),
        key: None,
        started_by: None,
        labels: Labels::default(),
    }
}

/// Returns `record` with its number set to `number`.
pub(crate) fn numbered(record: &Record, number: u64) -> Record {
    Record {
        number: NonZeroU64::new(number).unwrap(),
        ..record.clone()
    }
}

/// Returns `record` with the run ended, as completed at [`at`].
pub(crate) fn completed(record: &Record) -> Record {
    let mut ended = record.clone();
    ended.run.status = Status::Completed {
        output: serde_json::json!({}),
        ended_at: at(),
    };
    ended
}
