// SPDX-License-Identifier: Apache-2.0
//! A step writes what its commands ask for, each open in the record after it, and each that the record after it opens; and a hand-out is made by the machine's own function, of one attempt that may be handed out.

use std::num::{NonZeroU32, NonZeroU64};
use std::time::Duration;

use check::Graph;
use kept_runs::NextWrite;
use kinegraph_kept_live_runs::walking::{Kit, Walk};
use kinegraph_kept_live_runs::{FirstLimit, HandOut, StepWrite, Write};
use machine::{Step, apply, attempt_key, finish_key, record_after, record_handed_out};
use runs::record::{Firing, Open, Record, Worker};
use runs::{
    Attempt, AttemptKey, Command, Ended, Instant, Made, Occurrence, RunId, Settled, TimerKey,
    TimerName,
};

use crate::stepped::{FirstStep, at, completed, first_step, numbered, seen, thin};

/// Returns the step that takes the settlement of `run`'s first attempt that the runners' case `thin_retried` gives, a failure that is retried, a second after [`at`], and the record after it, in which the job is still open and its newest attempt is the retry.
fn retried(graph: &Graph, run: &FirstStep) -> (Step, Record) {
    let ours = asked(&run.step);
    let case = runner::case("thin_retried").unwrap();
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
            Command::Cancel { key: _ }
            | Command::SetTimer { key: _, at: _ }
            | Command::Finish { key: _, ended: _ } => None,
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

/// A `cancel` writes nothing, beside another command and beside `finish`, and is refused where the record after the step still holds its job open.
///
/// Scenario: steps of the thin run `r1` that take occurrence 1, from its first record: with a `cancel` of its attempt's job and then `finish`, completed, to the record after its first step completed with nothing open; and with the step's commands after a `cancel` of that job, to the record after that step, which holds the job open; and with those commands after a `cancel` of a job that the run does not hold open.
///
/// Expected behavior:
/// - the first is made, and writes nothing;
/// - the second is not made;
/// - the third is made, and writes the step's attempt alone.
#[test]
fn a_cancel_writes_nothing_and_leaves_its_job_closed() {
    let graph = thin();
    let run = first_step(&graph, "r1");
    let ours = asked(&run.step);
    let mut ended = completed(&run.after);
    ended.run.open.clear();
    let of_ours = Command::Cancel {
        key: ours.job.clone(),
    };
    let of_another = Command::Cancel {
        key: asked(&first_step(&graph, "r2").step).job,
    };
    let step = |first: &Command, rest: &[Command], after: &Record| {
        let commands = [std::slice::from_ref(first), rest].concat();
        StepWrite::new(NonZeroU64::MIN, &commands, &run.before, after)
    };

    let closing = step(&of_ours, &[finish("r1", None)], &ended).unwrap();
    let open = step(&of_ours, &run.step.commands, &run.after);
    let beside = step(&of_another, &run.step.commands, &run.after).unwrap();

    assert_eq!(closing.writes(), &[][..]);
    assert_eq!(open, None);
    assert_eq!(beside.writes(), &[Write::Attempt(Box::new(ours))][..]);
}

/// With no runner, a step writes that the attempt at the work of a mounted process settles as failed with `attempt.no_runner`, at the instant given, in place of the attempt, and every other write as it was.
///
/// Scenario: two steps of the suite's document of two mounted processes after a wait, read in the step's writes as the suite's walk makes them: the first, which asks for a refund and sets the wait's timer; and the one that takes the timer's firing, recorded 30 seconds in, which asks for the work of `pack` and of `label`. The first is asked again for its writes with no runner.
///
/// Expected behavior:
/// - the first writes the refund's attempt and the timer, and the same again;
/// - the second writes two things, that the attempt at `pack` has no runner and then that the one at `label` has none, each at a second after the firing;
/// - the occurrence of each is its attempt settled with the failure that [`Made::no_runner`] gives, which the engine made.
#[test]
fn a_mounted_attempt_is_settled_in_place_of_being_opened() {
    let kit = Kit::new().unwrap();
    let space = "shop".parse().unwrap();
    let mut walk = Walk::start(&kit.packing, &space, "r1", kit.at(0, 0)).unwrap();

    let (first, stepped) = walk.next_step().unwrap();
    walk.stepped(stepped);
    let fired = Occurrence::TimerFired {
        key: walk.timer("pause"),
    };
    walk.recorded(fired, kit.at(0, 30));
    let (second, stepped) = walk.next_step().unwrap();
    walk.stepped(stepped);

    let refund = Write::Attempt(Box::new(walk.attempt("refund").unwrap().clone()));
    let pause = Write::Timer {
        key: walk.timer("pause"),
        at: kit.at(0, 30),
    };
    assert_eq!(first.writes(), &[refund, pause][..]);
    let [Write::NoRunner(pack), Write::NoRunner(label)] = second.writes() else {
        panic!("{:?}", second.writes());
    };
    for (node, none) in [("pack", pack), ("label", label)] {
        assert_eq!(none.at(), kit.at(0, 31), "{node}");
        assert_eq!(
            none.occurrence(),
            Occurrence::AttemptSettled {
                key: walk.attempt(node).unwrap().key.clone(),
                settlement: Settled::Made(Made::no_runner()),
            },
            "{node}"
        );
    }
}

/// A step is not made where its record's write is not the next, where it asks `finish` and does not end the run with it and no other write, as the record ends it, or ends the run with no `finish`, or where an attempt that it writes is not of its record's run or is not open in the record after it as it asks for it.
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
