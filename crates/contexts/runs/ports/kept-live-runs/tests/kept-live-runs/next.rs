// SPDX-License-Identifier: Apache-2.0
//! A write is the next after the record that it was made from, and of its run, by its type; a step writes only attempts of its record's run; and a hand-out is made by the machine's own function, of one attempt that may be handed out.

use std::num::NonZeroU64;

use check::Graph;
use kinegraph_kept_live_runs::{HandOut, NextWrite, StepWrite, Write};
use machine::{Seen, Step, apply, judge_start, record_after, record_at_start, record_handed_out};
use runs::record::{Record, RecordWrite, Status, Worker};
use runs::{Attempt, AttemptKey, Command, Instant, Labels, Occurrence, RunId};

/// The instant at which each run of these tests starts and takes its first step.
fn at() -> Instant {
    "2026-12-23T09:00:00Z".parse().unwrap()
}

/// Returns the graph of the runners' thin workflow.
fn thin() -> Graph {
    let case = (runner::cases().into_iter())
        .find(|case| case.name == "thin_big")
        .unwrap();
    let lock = format!(r#"{{"lock": 1, "kinds": [{}]}}"#, case.manifests.join(", "));
    let lock = check::check_lock_file(&check::parse(&lock, None).unwrap()).unwrap();
    check::check(&check::parse(case.document, None).unwrap(), &lock).unwrap()
}

/// A run of the thin workflow of an order of 500 cents, as its start wrote its record, and as its first step left it.
struct Walked {
    /// The record that the start wrote, numbered 1.
    before: Record,
    /// The record after the first step, numbered 2, whose job `refund` is open.
    after: Record,
    /// The first step.
    step: Step,
}

/// Returns the run `run` of `graph`, started and stepped once at [`at`].
fn walked(graph: &Graph, run: &str) -> Walked {
    let event = serde_json::json!({"order_id": "o1", "cents": 500});
    let started = judge_start(
        graph,
        RunId(run.to_owned()),
        "shop".parse().unwrap(),
        None,
        event,
    )
    .unwrap();
    let seen = Seen {
        workflow: graph.name().clone(),
        key: None,
        started_by: None,
        labels: Labels::default(),
    };
    let before = record_at_start(graph.digest(), &started, at(), &seen);
    let started = Occurrence::Started(started);
    let step = apply(graph, graph.digest(), None, &started, at()).unwrap();
    let after = record_after(&before, graph, &started, at(), &step, &seen);
    Walked {
        before,
        after,
        step,
    }
}

/// Returns the attempt that `step` asks for.
fn asked(step: &Step) -> Attempt {
    (step.commands.iter())
        .find_map(|command| match command {
            Command::Run(attempt) => Some(attempt.clone()),
            Command::SetTimer { key: _, at: _ } | Command::Finish { key: _, ended: _ } => None,
        })
        .unwrap()
}

/// Returns `record` with its number set to `number`.
fn numbered(record: &Record, number: u64) -> Record {
    Record {
        number: NonZeroU64::new(number).unwrap(),
        ..record.clone()
    }
}

/// Returns `record` with the run ended, as completed at [`at`].
fn completed(record: &Record) -> Record {
    let mut ended = record.clone();
    ended.run.status = Status::Completed {
        output: serde_json::json!({}),
        ended_at: at(),
    };
    ended
}

/// A write that changes nothing, and one that is the next and changes what it carries, are each made from their two records, the one that ends the run among them, and each names the run.
///
/// Scenario: writes of the thin run `r1`: from its first record to itself; from it to the record after the first step; and from it to that record with the run completed.
///
/// Expected behavior:
/// - each is made, says that it was made from 1 and names `r1`, and holds the parts changed after 1 of the record after, as `RecordWrite::of` makes them.
#[test]
fn a_write_that_changes_nothing_or_is_the_next_is_made() {
    let graph = thin();
    let run = walked(&graph, "r1");
    let afters = [run.before.clone(), run.after.clone(), completed(&run.after)];

    for after in afters {
        let made = NextWrite::after(&run.before, &after).unwrap();

        assert_eq!(
            (made.run(), made.made_from(), made.record()),
            (
                &RunId("r1".to_owned()),
                NonZeroU64::MIN,
                &RecordWrite::of(&after, Some(NonZeroU64::MIN))
            )
        );
    }
}

/// A write that is not the next after its record, or not of its run, is not made.
///
/// Scenario: writes from the thin run `r1`'s first record to: the record after the first step of the run `r2`; the first record numbered 2, which changes no part; the record after the first step numbered 3; that record with the run's own fields changed at 3; that record numbered 1; and the first record with the run completed and no part changed.
///
/// Expected behavior:
/// - none is made.
#[test]
fn a_write_that_is_not_the_next_after_its_record_is_refused() {
    let graph = thin();
    let run = walked(&graph, "r1");
    let mut changed_past = run.after.clone();
    changed_past.run.changed = NonZeroU64::new(3).unwrap();
    let afters = [
        walked(&graph, "r2").after,
        numbered(&run.before, 2),
        numbered(&run.after, 3),
        changed_past,
        numbered(&run.after, 1),
        completed(&run.before),
    ];

    assert_eq!(
        afters.map(|after| NextWrite::after(&run.before, &after).is_some()),
        [false; 6]
    );
}

/// A step writes only attempts of its record's run.
///
/// Scenario: steps of the thin run `r1` that take occurrence 1 and write its first step's record: with the attempt that the step asked for; with the attempt that the first step of the run `r2` asked for; with `r1`'s attempt whose job is `r2`'s; and with `r1`'s attempt whose key is `r2`'s.
///
/// Expected behavior:
/// - the first is made, with its number, its writes and its record's write; none of the other three is.
#[test]
fn a_step_writes_only_attempts_of_its_record_s_run() {
    let graph = thin();
    let (run, other) = (walked(&graph, "r1"), walked(&graph, "r2"));
    let record = NextWrite::after(&run.before, &run.after).unwrap();
    let step = |attempt: Attempt| {
        let writes = vec![Write::Attempt(Box::new(attempt))];
        StepWrite::new(NonZeroU64::MIN, writes, record.clone())
    };

    let made = step(asked(&run.step)).unwrap();

    assert_eq!(
        (made.taken(), made.writes(), made.record()),
        (
            NonZeroU64::MIN,
            &[Write::Attempt(Box::new(asked(&run.step)))][..],
            &record
        )
    );
    let job_of_other = Attempt {
        job: asked(&other.step).job,
        ..asked(&run.step)
    };
    let key_of_other = Attempt {
        key: asked(&other.step).key,
        ..asked(&run.step)
    };
    assert_eq!(
        [asked(&other.step), job_of_other, key_of_other].map(|attempt| step(attempt).is_none()),
        [true; 3]
    );
}

/// A hand-out is made by the machine's own function, of an attempt that may be handed out, with the record after it.
///
/// Scenario: hand-outs from the record after the thin run `r1`'s first step: of its attempt at `refund`, to a worker, at the step's instant; of an attempt that the run never had; of the attempt a second before it is ready; of the attempt again, from the record after its hand-out; and of the attempt from that first record with the run completed, which the machine changes and whose write ends the run.
///
/// Expected behavior:
/// - the first is made, with its attempt, its instant, the write of the record that the machine gives after it, and that record;
/// - none of the other four is made.
#[test]
fn a_hand_out_is_made_only_of_an_attempt_that_may_be_handed_out() {
    let graph = thin();
    let run = walked(&graph, "r1");
    let key = asked(&run.step).key;
    let worker = Worker {
        name: "w1".to_owned(),
        build: "1".to_owned(),
    };
    let early: Instant = "2026-12-23T08:59:59Z".parse().unwrap();
    let after = record_handed_out(&run.after, &key, Some(&worker), at());

    let (made, record) = HandOut::new(&run.after, key.clone(), Some(&worker), at()).unwrap();

    assert_eq!(
        (made.attempt(), made.at(), made.record(), &record),
        (
            &key,
            at(),
            &NextWrite::after(&run.after, &after).unwrap(),
            &after
        )
    );
    let never = AttemptKey("never-asked-for".to_owned());
    assert_eq!(
        [
            HandOut::new(&run.after, never, None, at()),
            HandOut::new(&run.after, key.clone(), None, early),
            HandOut::new(&after, key.clone(), None, at()),
            HandOut::new(&completed(&run.after), key, None, at()),
        ]
        .map(|made| made.is_none()),
        [true; 4]
    );
}
