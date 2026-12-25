// SPDX-License-Identifier: Apache-2.0
//! A write is the next after the record that it was made from, and of its run, by its type; a step writes what its commands ask for, each open in the record after it, and each that the record after it opens; and a hand-out is made by the machine's own function, of one attempt that may be handed out.

use std::num::{NonZeroU32, NonZeroU64};
use std::time::Duration;

use check::Graph;
use kept_runs::NextWrite;
use kinegraph_kept_live_runs::{FirstLimit, HandOut, StepWrite, Write};
use machine::{
    Seen, Step, apply, attempt_key, finish_key, judge_start, record_after, record_at_start,
    record_handed_out,
};
use runs::record::{Firing, Open, Record, RecordWrite, Status, Worker};
use runs::{
    Attempt, AttemptKey, Command, Ended, Instant, Labels, Occurrence, RunId, TimerKey, TimerName,
};

/// The instant at which each run of these tests starts, and at which its first step is made.
fn at() -> Instant {
    "2026-12-23T09:00:00Z".parse().unwrap()
}

/// Returns the graph of the runners' thin workflow.
fn thin() -> Graph {
    let case = (runner::cases().into_iter())
        .find(|case| case.name == "thin_big")
        .unwrap();
    case.graph().unwrap()
}

/// A run of the thin workflow of an order of 500 cents, as its start wrote its record, and as its first step left it.
struct FirstStep {
    /// The record that the start wrote, numbered 1.
    before: Record,
    /// The record after the first step, numbered 2, whose job `refund` is open.
    after: Record,
    /// The first step.
    step: Step,
}

/// Returns the run `run` of `graph`, started and stepped once at [`at`].
fn first_step(graph: &Graph, run: &str) -> FirstStep {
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
fn seen(graph: &Graph) -> Seen {
    Seen {
        workflow: graph.name().clone(),
        key: None,
        started_by: None,
        labels: Labels::default(),
    }
}

/// Returns the step that takes the settlement of `run`'s first attempt that the runners' case `thin_retried` gives, a failure that is retried, a second after [`at`], and the record after it, in which the job is still open and its newest attempt is the retry.
fn retried(graph: &Graph, run: &FirstStep) -> (Step, Record) {
    let ours = asked(&run.step);
    let case = (runner::cases().into_iter())
        .find(|case| case.name == "thin_retried")
        .unwrap();
    let settlement = case.settlement(&ours.node, NonZeroU32::MIN).unwrap();
    let settled = Occurrence::AttemptSettled {
        key: ours.key,
        settlement: settlement.clone(),
    };
    let later = at().later_by(Duration::from_secs(1));
    let step = apply(
        graph,
        graph.digest(),
        Some(&run.step.state),
        &settled,
        later,
    )
    .unwrap();
    let after = record_after(&run.after, graph, &settled, later, &step, &seen(graph));
    (step, after)
}

/// Returns the command `finish` of the run `run`, completed with the output that [`completed`] writes, or with `ended` where one is given.
fn finish(run: &str, ended: Option<Ended>) -> Command {
    Command::Finish {
        key: finish_key(&RunId(run.to_owned())),
        ended: ended.unwrap_or(Ended::Completed {
            output: serde_json::json!({}),
        }),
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

/// Returns `record` with the newest attempt of its firing that has outside work changed by `change`.
fn newest(record: &Record, change: impl FnOnce(&mut runs::record::Attempt)) -> Record {
    let mut changed = record.clone();
    let newest = (changed.firings.iter_mut())
        .find_map(Firing::newest_mut)
        .unwrap();
    change(newest);
    changed
}

/// Returns `record` with a timer `set` open beside what it holds open, due at [`at`], set by the firing of the attempt that it holds.
fn timed(record: &Record) -> Record {
    let mut timed = record.clone();
    let firing = (record.firings.iter())
        .find(|firing| firing.work.is_some())
        .unwrap();
    timed.run.open.push(Open::Timer {
        node: firing.node.clone(),
        tag: firing.tag.clone(),
        key: TimerKey("set".to_owned()),
        name: TimerName::Wait,
        at: at(),
    });
    timed
}

/// Returns the command that sets the timer `set`, due at [`at`].
fn set_timer() -> Command {
    Command::SetTimer {
        key: TimerKey("set".to_owned()),
        at: at(),
    }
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
    let run = first_step(&graph, "r1");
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
    let run = first_step(&graph, "r1");
    let mut changed_past = run.after.clone();
    changed_past.run.changed = NonZeroU64::new(3).unwrap();
    let afters = [
        first_step(&graph, "r2").after,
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

/// A step writes each command's write, in their order, and nothing for `finish`, where each is open in the record after it, and the record's write is the next.
///
/// Scenario: steps of the thin run `r1` that take occurrence 1 and write its first step's record: with the commands that the step asked for; with those and a timer whose key and instant the record after it also holds open; and a step that asks only `finish`, completed, and writes that record completed, with nothing open. Then the step from that first step's record that takes the settlement of its attempt as a failure that is retried, with the retry's commands.
///
/// Expected behavior:
/// - the first is made, with its number, the attempt that the step asked for as its one write, and its record's write;
/// - the second writes that attempt and then the timer;
/// - the third is made, and writes nothing;
/// - the retry's step is made, and writes the retry's one attempt.
#[test]
fn a_step_writes_what_its_commands_ask_for_open() {
    let graph = thin();
    let run = first_step(&graph, "r1");
    let (commands, with_set) = (&run.step.commands, timed(&run.after));
    let set = [&commands[..], &[set_timer()]].concat();
    let mut ended = completed(&run.after);
    ended.run.open.clear();
    let (retry, retry_after) = retried(&graph, &run);

    let made = StepWrite::new(NonZeroU64::MIN, commands, &run.before, &run.after).unwrap();
    let with_timer = StepWrite::new(NonZeroU64::MIN, &set, &run.before, &with_set).unwrap();
    let finish = [finish("r1", None)];
    let finished = StepWrite::new(NonZeroU64::MIN, &finish, &run.before, &ended).unwrap();
    let again = StepWrite::new(NonZeroU64::MIN, &retry.commands, &run.after, &retry_after);

    let attempt = Write::Attempt(Box::new(asked(&run.step)));
    assert_eq!(
        (made.taken(), made.writes(), made.record()),
        (
            NonZeroU64::MIN,
            &[attempt.clone()][..],
            &NextWrite::after(&run.before, &run.after).unwrap()
        )
    );
    let timer = Write::Timer {
        key: TimerKey("set".to_owned()),
        at: at(),
    };
    assert_eq!(with_timer.writes(), &[attempt, timer][..]);
    assert_eq!(finished.writes(), &[][..]);
    let retried = Write::Attempt(Box::new(asked(&retry)));
    assert_eq!(again.unwrap().writes(), &[retried][..]);
}

/// A step is not made where its record's write is not the next, where it asks `finish` and does not end the run with it alone, as the record ends it, or ends the run with no `finish`, or where an attempt that it writes is not of its record's run or is not open in the record after it as it asks for it.
///
/// Scenario: steps of the thin run `r1` that take occurrence 1, made from its first record: to the record after the first step of the run `r2`, with that step's commands; to `r1`'s first step's record numbered 3, with the step's commands; to that record completed, with the step's attempt and `finish`, completed, beside it; to that record completed with nothing open: with `finish` cancelled, with `finish` of `r2`, and with no command; to `r1`'s first step's record, with the step's attempt and `finish` beside it; from that record to the one after its attempt is handed out, with `finish` alone; and to `r1`'s first step's record, asking for the attempt that the step asked for and, beside it: the one that `r2`'s first step asked for; `r1`'s with the job of `r2`'s; `r1`'s with the key of `r2`'s; `r1`'s numbered 2, its key made again; and `r1`'s ready a second early.
///
/// Expected behavior:
/// - none is made.
#[test]
fn a_step_whose_write_or_attempt_is_not_its_record_s_is_refused() {
    let graph = thin();
    let (run, other) = (first_step(&graph, "r1"), first_step(&graph, "r2"));
    let commands = &run.step.commands;
    let ours = asked(&run.step);
    let second = NonZeroU32::new(2).unwrap();
    let asking = [
        asked(&other.step),
        Attempt {
            job: asked(&other.step).job,
            ..ours.clone()
        },
        Attempt {
            key: asked(&other.step).key,
            ..ours.clone()
        },
        Attempt {
            attempt: second,
            key: attempt_key(&ours.job, second),
            ..ours.clone()
        },
        Attempt {
            not_before: "2026-12-23T08:59:59Z".parse().unwrap(),
            ..ours.clone()
        },
    ];
    let step = |commands: &[Command], after: &Record| {
        StepWrite::new(NonZeroU64::MIN, commands, &run.before, after)
    };

    let mut ended = completed(&run.after);
    ended.run.open.clear();
    let handed = record_handed_out(&run.after, &ours.key, None, at());
    let beside = [Command::Run(ours.clone()), finish("r1", None)];

    let mut made = vec![
        step(&other.step.commands, &other.after),
        step(commands, &numbered(&run.after, 3)),
        step(&beside, &completed(&run.after)),
        step(&[finish("r1", Some(Ended::Cancelled))], &ended),
        step(&[finish("r2", None)], &ended),
        step(&[], &ended),
        step(&beside, &run.after),
        StepWrite::new(NonZeroU64::MIN, &[finish("r1", None)], &run.after, &handed),
    ];
    made.extend(asking.map(|attempt| {
        let beside = [Command::Run(ours.clone()), Command::Run(attempt)];
        step(&beside, &run.after)
    }));

    assert_eq!(
        made.iter().map(Option::is_none).collect::<Vec<_>>(),
        [true; 13]
    );
}

/// A step is not made where the record after it does not hold open, as the step writes it, an attempt or a timer that it writes, or holds one open that the record before it did not and the step does not write.
///
/// Scenario: steps of the thin run `r1` that take occurrence 1, from its first record, with the commands that its first step asked for, to that step's record with: the attempt's job closed; the job handed out; the attempt handed out; the attempt ended; and the attempt as it stands, with a timer set beside it. Then that step's record with nothing asked for; that record with a timer open, with the step's commands alone; and, from that step's record, the step that takes the settlement of its attempt as a failure that is retried, with nothing asked for, though the record after it opens the retry.
///
/// Expected behavior:
/// - none is made.
#[test]
fn a_step_whose_writes_are_not_those_open_after_it_is_refused() {
    let graph = thin();
    let run = first_step(&graph, "r1");
    let commands = &run.step.commands;
    let set = [&commands[..], &[set_timer()]].concat();
    let mut closed = run.after.clone();
    closed.run.open.clear();
    let mut job_handed = run.after.clone();
    for open in &mut job_handed.run.open {
        if let Open::Job {
            node: _,
            tag: _,
            key: _,
            kind: _,
            handed_out,
        } = open
        {
            *handed_out = true;
        }
    }
    let afters = [
        closed,
        job_handed,
        newest(&run.after, |newest| newest.handed_out_at = Some(at())),
        newest(&run.after, |newest| newest.ended_at = Some(at())),
    ];
    let step = |commands: &[Command], after: &Record| {
        StepWrite::new(NonZeroU64::MIN, commands, &run.before, after)
    };

    let mut made: Vec<_> = (afters.iter()).map(|after| step(commands, after)).collect();
    made.push(step(&set, &run.after));
    made.push(step(&[], &run.after));
    made.push(step(commands, &timed(&run.after)));
    let (_, retry_after) = retried(&graph, &run);
    made.push(StepWrite::new(
        NonZeroU64::MIN,
        &[],
        &run.after,
        &retry_after,
    ));

    assert_eq!(
        made.iter().map(Option::is_none).collect::<Vec<_>>(),
        [true; 8]
    );
}

/// A hand-out is made by the machine's own function, of an attempt that may be handed out, with its first limit and the record after it.
///
/// Scenario: hand-outs from the record after the thin run `r1`'s first step: of its attempt at `refund`, to a worker, at the step's instant; of an attempt that the run never had; of the attempt a second before it is ready; of the attempt again, from the record after its hand-out; and of the attempt from that first record with the run completed, which the machine changes and whose write ends the run.
///
/// Expected behavior:
/// - the first is made, with its attempt, its instant, the first limit that `FirstLimit::handed_out` gives for its worker, its instant and its timeout, the write of the record that the machine gives after it, and that record;
/// - none of the other four is made.
#[test]
fn a_hand_out_is_made_only_of_an_attempt_that_may_be_handed_out() {
    let graph = thin();
    let run = first_step(&graph, "r1");
    let attempt = asked(&run.step);
    let key = attempt.key.clone();
    let worker = Worker {
        name: "w1".to_owned(),
        build: "1".to_owned(),
    };
    let early: Instant = "2026-12-23T08:59:59Z".parse().unwrap();
    let after = record_handed_out(&run.after, &key, Some(&worker), at());

    let (made, record) = HandOut::new(&run.after, &attempt, Some(&worker), at()).unwrap();

    assert_eq!(
        (
            made.attempt(),
            made.at(),
            made.first_limit(),
            made.record(),
            &record
        ),
        (
            &key,
            at(),
            FirstLimit::handed_out(Some(&worker), at(), attempt.timeout_seconds),
            &NextWrite::after(&run.after, &after).unwrap(),
            &after
        )
    );
    let never = Attempt {
        key: AttemptKey("never-asked-for".to_owned()),
        ..attempt.clone()
    };
    assert_eq!(
        [
            HandOut::new(&run.after, &never, None, at()),
            HandOut::new(&run.after, &attempt, None, early),
            HandOut::new(&after, &attempt, None, at()),
            HandOut::new(&completed(&run.after), &attempt, None, at()),
        ]
        .map(|made| made.is_none()),
        [true; 4]
    );
}
