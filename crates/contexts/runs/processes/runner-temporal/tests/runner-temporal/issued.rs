// SPDX-License-Identifier: Apache-2.0
//! What the runner issues for each command of a step (Temporal runner §4, §5): an activity for a `run`, with its id, type, queue, limits and argument, and the attempt's settlement for one of a mounted process's work; a timer for a `set_timer`; the program's end for a `finish`; and the trace that the program writes of its draw.

use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::time::Duration;

use access::Space;
use graphs::{KindName, Name};
use kinegraph_runner_temporal::{Activity, ActivityId, Issued, Queues, issued, trace_of_draw};
use runs::{
    Attempt, AttemptKey, Command, Ended, FinishKey, Job, JobKey, LOST_AFTER, Made, Occurrence,
    Settled, TimerKey, Work,
};
use serde_json::Value;

use crate::carried::mounted::packed;
use crate::{attempt_of, instant, run, shop};

/// A trace as the Trace Context writes one.
const TRACE: &str = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-00";

/// Returns the queues of a server whose own queue is `kinegraph`, and which names the queue `shop-{space}` for the namespace `shop`, `mail` for `mail`, and `{space}-both-{space}` for `both`.
fn queues() -> Queues {
    let named = [
        ("shop", "shop-{space}"),
        ("mail", "mail"),
        ("both", "{space}-both-{space}"),
    ];
    let of_namespace = (named.iter())
        .map(|(namespace, queue)| ((*namespace).to_owned(), (*queue).to_owned()))
        .collect::<BTreeMap<_, _>>();
    Queues::new("kinegraph".to_owned(), of_namespace)
}

/// Returns what is issued for `command`, a command of the run of the space `shop`, of a graph that holds an effect at `refund` and a mounted process at `pack`.
fn issued_of(command: &Command) -> Issued {
    issued(command, &packed(), &shop(), &run(), &queues())
}

/// Returns the name of the row of temporal §4 that `issued` is of.
fn row_of(issued: &Issued) -> &'static str {
    match issued {
        Issued::Activity(_) => "an activity",
        Issued::Settled(_) => "the attempt's settlement",
        Issued::Timer { key: _, at: _ } => "a timer",
        Issued::Nothing => "nothing",
        Issued::End => "the end of the program",
    }
}

/// Each command is issued as its row of temporal §4 says: a `run` as an activity, but for the work of a mounted process, whose attempt is settled; a `set_timer` as a timer until its instant, and a `finish` as the program's end.
///
/// Scenario: what is issued is made of an attempt at the refund, of one at `pack`, of a mounted process, of a timer of the wait `pause`, of a `cancel` of the job at `pack`, and of the run's end.
///
/// Expected behavior:
/// - the attempt is issued as an activity, which names its attempt's key;
/// - the attempt at `pack` is issued as its settlement, as failed with `attempt.no_runner`, and nothing of Temporal's;
/// - the timer is issued as a timer with its key and its instant;
/// - nothing is issued for the `cancel`;
/// - the end is issued as the program's end.
#[test]
fn each_command_is_issued_as_its_row_says() {
    let timer = Command::SetTimer {
        key: TimerKey("pause/main".to_owned()),
        at: instant("2027-01-24T09:30:00Z"),
    };
    let finish = Command::Finish {
        key: FinishKey("finish".to_owned()),
        ended: Ended::Cancelled,
    };
    let pack = Attempt {
        key: AttemptKey("pack/main/1".to_owned()),
        job: JobKey("pack/main".to_owned()),
        node: Name("pack".to_owned()),
        ..attempt_of("shop.pack")
    };
    let cancel = Command::Cancel {
        key: pack.job.clone(),
    };
    let settled = Issued::Settled(Box::new(Occurrence::AttemptSettled {
        key: pack.key.clone(),
        settlement: Settled::Made(Made::no_runner()),
    }));
    let rows = [
        (Command::Run(attempt_of("shop.refund")), "an activity"),
        (timer, "a timer"),
        (finish, "the end of the program"),
        (Command::Run(pack), "the attempt's settlement"),
        (cancel, "nothing"),
    ];
    for (command, row) in &rows {
        assert_eq!(row_of(&issued_of(command)), *row, "{command:?}");
    }

    let Issued::Activity(activity) = issued_of(&rows[0].0) else {
        panic!("a `run` is issued as an activity");
    };
    assert_eq!(*activity.key(), AttemptKey("refund/main/1".to_owned()));
    let set = Issued::Timer {
        key: TimerKey("pause/main".to_owned()),
        at: instant("2027-01-24T09:30:00Z"),
    };
    assert_eq!(issued_of(&rows[1].0), set);
    assert_eq!(issued_of(&rows[2].0), Issued::End);
    assert_eq!(issued_of(&rows[3].0), settled);
}

/// An activity has its attempt's options: its id from the attempt's key, its type the kind as a node writes it, its queue that of its kind's namespace, both of its limits the attempt's `timeout_seconds`, the instant before which it must not start, a heartbeat at most 90 seconds apart, and one attempt of Temporal's as its constant.
///
/// Scenario: what is issued is made of an attempt at the refund of the kind `shop.refund`, version 1, of 30 seconds, not to start before 09:30.
///
/// Expected behavior:
/// - its id is the SHA-256 of `refund/main/1`, its type `shop.refund@1`, and its queue `shop-shop`;
/// - it may wait 30 seconds for a worker, and run 30 seconds once one starts it;
/// - it must not start before 09:30;
/// - a heartbeat comes at most `LOST_AFTER`, the 90 seconds with no beat, apart;
/// - `Activity::MAXIMUM_ATTEMPTS` is 1.
#[test]
fn an_activity_has_its_attempt_s_options() {
    let refund = Command::Run(attempt_of("shop.refund"));
    let Issued::Activity(activity) = issued_of(&refund) else {
        panic!("a `run` is issued as an activity");
    };
    assert_eq!(activity.id(), ActivityId::of_key("refund/main/1"));
    assert_eq!(activity.type_name(), "shop.refund@1");
    assert_eq!(activity.queue(), "shop-shop");
    assert_eq!(activity.schedule_to_start(), Duration::from_secs(30));
    assert_eq!(activity.start_to_close(), Duration::from_secs(30));
    assert_eq!(activity.not_before(), instant("2026-12-25T09:30:00Z"));
    assert_eq!(Activity::HEARTBEAT, LOST_AFTER);
    assert_eq!(Activity::MAXIMUM_ATTEMPTS, 1);
}

/// A job goes to the queue that the settings name for its kind's namespace, with each `{space}` written as its space; to the namespace's own name where they name none; and to the server's queue for one of kinegraph's own kinds.
///
/// Scenario: the queue is asked for jobs of kinds of the namespaces `shop`, `mail`, `both` and `crm`, and of a kind of kinegraph's own, in the spaces `shop` and `acme`.
///
/// Expected behavior:
/// - of `shop`, `shop-shop` in the space `shop` and `shop-acme` in `acme`;
/// - of `mail`, which names no space, `mail` in either;
/// - of `both`, which names the space twice, `acme-both-acme` in `acme`;
/// - of `crm`, which the settings leave out, `crm`;
/// - of a kind of kinegraph's own, the server's queue `kinegraph`.
#[test]
fn a_job_goes_to_the_queue_of_its_kind_s_namespace() {
    let acme: Space = "acme".parse().unwrap();
    let rows = [
        ("shop.refund", shop(), "shop-shop"),
        ("shop.refund", acme.clone(), "shop-acme"),
        ("mail.send", shop(), "mail"),
        ("mail.send", acme.clone(), "mail"),
        ("both.note", acme, "acme-both-acme"),
        ("crm.note", shop(), "crm"),
        ("approve", shop(), "kinegraph"),
    ];
    for (kind, space, queue) in rows {
        let of = queues().of(&KindName(kind.to_owned()), &space);
        assert_eq!(of, queue, "{kind} in {}", space.as_str());
    }
}

/// An activity's one argument is the job that a worker is handed, in its members' order, without `deadline`.
///
/// Scenario: the argument is made of the activity of the second attempt at the refund, `refund/main/2`, which reads the secret `shop_key`, under a trace.
///
/// Expected behavior:
/// - it is the job that a worker would be handed for the attempt, numbered 2, with its `deadline` taken out;
/// - its members are `key`, `attempt`, `kind`, `version`, `run`, `node`, `tag`, `space`, `given`, `secrets` and `trace`, in that order, with no `connection`.
#[test]
fn the_argument_is_the_job_without_its_deadline() {
    let attempt = Attempt {
        key: AttemptKey("refund/main/2".to_owned()),
        attempt: NonZeroU32::new(2).unwrap(),
        ..attempt_of("shop.refund")
    };
    let Issued::Activity(activity) = issued_of(&Command::Run(attempt.clone())) else {
        panic!("a `run` is issued as an activity");
    };
    let job = Job {
        key: JobKey("refund/main".to_owned()),
        attempt: NonZeroU32::new(2).unwrap(),
        space: shop(),
        work: Work::Effect {
            kind: attempt.kind,
            version: attempt.version,
            run: run(),
            node: attempt.node,
            tag: attempt.tag,
            config: attempt.config,
            connection: None,
            secrets: attempt.secrets,
        },
        deadline: instant("2026-12-25T09:30:30Z"),
        trace: TRACE.to_owned(),
    };
    let mut handed = serde_json::to_value(job).unwrap();
    handed.as_object_mut().unwrap().shift_remove("deadline");

    let argument = activity.argument(TRACE).unwrap();

    assert_eq!(argument, handed);
    let members: Vec<&str> = (argument.as_object().unwrap().keys())
        .map(String::as_str)
        .collect();
    let written = [
        "key", "attempt", "kind", "version", "run", "node", "tag", "space", "given", "secrets",
        "trace",
    ];
    assert_eq!(members, written);
    assert_eq!(argument["trace"], Value::from(TRACE));
}

/// The program writes the same trace of the same draw: the trace's id of the first two numbers, the first its high half, and the parent's id of the third, a low half or a parent's id of zero written as 1.
///
/// Scenario: traces are written of a draw of three zeros, of one whose high half is `0xabc`, whose low half is zero and whose parent's id is 7, and of one of three of the most.
///
/// Expected behavior:
/// - three zeros give the trace's id 1 and the parent's id 1;
/// - the second gives `0xabc` then 1 as the trace's id, and 7 as the parent's;
/// - the most give 32 and 16 `f`s.
#[test]
fn the_program_writes_the_same_trace_of_the_same_draw() {
    let rows = [
        (
            [0, 0, 0],
            "00-00000000000000000000000000000001-0000000000000001-00",
        ),
        (
            [0xabc, 0, 7],
            "00-0000000000000abc0000000000000001-0000000000000007-00",
        ),
        (
            [u64::MAX; 3],
            "00-ffffffffffffffffffffffffffffffff-ffffffffffffffff-00",
        ),
    ];
    for (draw, trace) in rows {
        assert_eq!(trace_of_draw(draw), trace, "{draw:?}");
    }
}
