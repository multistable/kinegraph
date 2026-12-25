// SPDX-License-Identifier: Apache-2.0
//! What a refusal of a `beat` or a `settle` ends, against the test server: its attempt alone. A reply to either that is not read ends its attempt too, and never the worker (worker §3). The twin of the Python package's `test_worker_alone.py`; how a worker asks a refused call again, and which refusals of a `take` end it, is in `refused.rs`.
//!
//! Each worker here ends where the test server refuses a `take` for good.

use std::future::pending;
use std::time::Duration;

use serde_json::json;

use super::desk::{Desk, PROBLEM, Reply, answered, go_on, problem, raw};
use super::given::{ran, told};
use super::{
    NAMED, by_call, calls, done, ending, job, jobs, kind, lines, order, plain, refusal, served,
    take, wait,
};
use super::{Order, Slip};
use crate::worker::Pace;
use crate::{Failed, Job, Worker};

/// Returns the refusal of a call of the worker's as `forbidden`, which names the permission `work`.
fn forbidden() -> Reply {
    let refused = problem(403, "refused", "forbidden", &json!({"permission": "work"})).unwrap();
    answered(403, &refused, &[PROBLEM])
}

/// Returns the refusal of a call of the worker's as `internal_error`, a fault of the server's own.
fn faulted() -> Reply {
    answered(
        500,
        &problem(500, "generic", "internal_error", &json!({})).unwrap(),
        &[PROBLEM],
    )
}

/// Returns the replies to beats that are answered `go_on`, more than a test's attempts ask.
fn going_on() -> Vec<(&'static str, Reply)> {
    (0..40).map(|_| ("beat", go_on())).collect()
}

/// Waits, for two seconds at most, until the worker has said a line that holds the text given, and gives a slip of the job's key.
async fn once_said(job: Job, config: Order, text: &str) -> Result<Slip, Failed> {
    for _ in 0..200 {
        if lines().iter().any(|line| line.contains(text)) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    Ok(Slip {
        slip_id: format!("{}{}", job.key(), config.order_id),
    })
}

/// A settlement refused for good ends nothing but its attempt: nothing more is done for it, as for `accepted`, and the worker takes its next job and settles it (worker §3).
///
/// Scenario: a worker of one slot is handed a job, whose settlement is refused as `forbidden`; it is then handed a second job, whose settlement is accepted, and the `take` after it is refused for good.
///
/// Expected behavior:
/// - the worker settles both jobs, takes again after each, and ends with the refusal of its last `take`;
/// - it says once that the first settlement was refused for good, by its reason and its class.
#[test]
fn a_settlement_refused_for_good_ends_nothing_but_its_attempt() {
    let desk = Desk::serving(None);
    let accepted = answered(200, &json!({"verdict": "accepted"}), &[]);
    by_call(
        &desk,
        vec![
            ("take", jobs(&[plain("k1")])),
            ("take", jobs(&[plain("k2")])),
            ("take", ending()),
            ("settle", forbidden()),
            ("settle", accepted),
        ],
    );

    let ended = refusal(served(&desk, Worker::default().carry(order()), &[]));

    assert_eq!(ended.reason(), "malformed");
    let asked = calls(&desk);
    let names = asked
        .iter()
        .map(|(name, _)| name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(names, ["take", "settle", "take", "settle", "take"]);
    assert_eq!(
        (&asked[1].1["key"], &asked[3].1["key"]),
        (&json!("k1"), &json!("k2"))
    );
    assert_eq!(
        lines(),
        [format!(
            "the settlement of the attempt at {NAMED} was refused for good, as `forbidden` of the class `refused`: nothing more is done for the attempt"
        )]
    );
}

/// A beat refused for good drops the work of its attempt alone, which settles nothing, as for `stop`, and the worker goes on (worker §3).
///
/// Scenario: a worker's attempt waits, and its first beat is refused as `forbidden`; the next `take` is refused for good.
///
/// Expected behavior:
/// - the work is dropped once, nothing is settled, and the worker says that its beat was refused for good, by its reason and its class;
/// - the worker takes again, and ends with the refusal of that `take`.
#[test]
fn a_beat_refused_for_good_cancels_the_work_and_the_worker_goes_on() {
    let desk = Desk::serving(None);
    by_call(
        &desk,
        vec![
            ("take", jobs(&[job("k1", "shop.wait@1", None, None, &[])])),
            ("take", ending()),
            ("beat", forbidden()),
        ],
    );

    let ended = refusal(served(&desk, Worker::default().carry(wait()), &[]));

    let dropped = done().1.into_iter().map(|(key, _)| key).collect::<Vec<_>>();
    assert_eq!(
        (ended.reason(), dropped),
        ("malformed", vec!["k1".to_owned()])
    );
    let names = calls(&desk)
        .into_iter()
        .map(|(name, _)| name)
        .collect::<Vec<_>>();
    assert_eq!(names, ["take", "beat", "take"]);
    assert_eq!(
        lines(),
        [format!(
            "the work of the attempt at {NAMED} is cancelled: its beat was refused for good, as `forbidden` of the class `refused`"
        )]
    );
}

/// A settlement refused as a fault of the server's own ends its attempt alone: the work of another attempt that the worker holds goes on and is settled, and the worker takes again.
///
/// Scenario: a worker of two slots is handed two jobs at once: `k1` of `shop.order@1`, whose settlement is refused as `internal_error`, and `k2`, whose work ends once the worker has said so; `k2`'s settlement is accepted, each beat is answered `go_on`, and the next `take` is refused for good once both are settled.
///
/// Expected behavior:
/// - `k1` and then `k2` is settled, and the worker asks a `take` for the slot that `k1` freed;
/// - the worker says once that `k1`'s settlement was refused for good, and drops no work.
#[test]
fn a_settlement_refused_as_a_fault_of_the_servers_leaves_the_other_attempt_to_settle() {
    let desk = Desk::serving(None);
    let accepted = answered(200, &json!({"verdict": "accepted"}), &[]);
    let mut replies = vec![
        (
            "take",
            jobs(&[plain("k1"), job("k2", "shop.after@1", None, None, &[])]),
        ),
        ("take", ending().after("settle", 2)),
        ("settle", faulted()),
        ("settle", accepted),
    ];
    replies.extend(going_on());
    by_call(&desk, replies);
    let after = kind("shop.after@1", |job, config| {
        once_said(job, config, "settlement of the attempt")
    });

    let ended = refusal(served(
        &desk,
        Worker::default().carry(order()).carry(after).max_jobs(2),
        &[],
    ));

    assert_eq!(ended.reason(), "malformed");
    let asked = calls(&desk);
    let settled = (asked.iter())
        .filter(|(name, _)| name == "settle")
        .map(|(_, body)| body["key"].clone())
        .collect::<Vec<_>>();
    assert_eq!(settled, [json!("k1"), json!("k2")]);
    let kinds = ["shop.after@1", "shop.order@1"];
    let takes = (asked.into_iter())
        .filter(|(name, _)| name == "take")
        .collect::<Vec<_>>();
    assert_eq!(takes, [take(2, 60, &kinds), take(1, 60, &kinds)]);
    assert_eq!(
        lines(),
        [format!(
            "the settlement of the attempt at {NAMED} was refused for good, as `internal_error` of the class `generic`: nothing more is done for the attempt"
        )]
    );
}

/// A beat refused as a fault of the server's own ends its attempt alone: the work of another attempt that the worker holds goes on and is settled, and the worker takes again.
///
/// Scenario: a worker of two slots is handed two jobs at once, whose work each ends once the worker has said that the work of an attempt is dropped; the first beat that either asks is refused as `internal_error`, every other is answered `go_on`, the one settlement is accepted, and the next `take` is refused for good once it is.
///
/// Expected behavior:
/// - the work of one attempt is dropped, and the worker says so once, for its beat;
/// - the other is settled, and the worker asks a `take` for the slot that the first freed.
#[test]
fn a_beat_refused_as_a_fault_of_the_servers_leaves_the_other_attempt_to_settle() {
    let desk = Desk::serving(None);
    let accepted = answered(200, &json!({"verdict": "accepted"}), &[]);
    let mut replies = vec![
        (
            "take",
            jobs(&[
                job("k1", "shop.after@1", None, None, &[]),
                job("k2", "shop.after@1", None, None, &[]),
            ]),
        ),
        ("take", ending().after("settle", 1)),
        ("settle", accepted),
        ("beat", faulted()),
    ];
    replies.extend(going_on());
    by_call(&desk, replies);
    let after = kind("shop.after@1", |job, config| {
        once_said(job, config, "is cancelled")
    });

    let ended = refusal(served(
        &desk,
        Worker::default().carry(after).max_jobs(2),
        &[],
    ));

    assert_eq!(ended.reason(), "malformed");
    let asked = calls(&desk);
    let settled = (asked.iter())
        .filter(|(name, _)| name == "settle")
        .map(|(_, body)| body["key"].clone())
        .collect::<Vec<_>>();
    assert_eq!(settled.len(), 1);
    let kinds = ["shop.after@1"];
    let takes = (asked.into_iter())
        .filter(|(name, _)| name == "take")
        .collect::<Vec<_>>();
    assert_eq!(takes, [take(2, 60, &kinds), take(1, 60, &kinds)]);
    assert_eq!(
        lines(),
        [format!(
            "the work of the attempt at {NAMED} is cancelled: its beat was refused for good, as `internal_error` of the class `generic`"
        )]
    );
}

/// Ends a tenth of a second after it starts, and gives a slip of the job's key.
async fn briefly(job: Job, config: Order) -> Result<Slip, Failed> {
    tokio::time::sleep(Duration::from_millis(100)).await;
    Ok(Slip {
        slip_id: format!("{}{}", job.key(), config.order_id),
    })
}

/// A beat refused for good after the work ended, while it was asked, leaves nothing to drop: the attempt settles nothing, as for `stop`, and the worker says so once.
///
/// Scenario: a worker that carries `shop.brief@1`, whose work ends a tenth of a second after it starts, beats every twentieth of a second and waits half a second after a refusal that asking again may mend; its first beat gets no reply, so the work ends while the beat waits, and the beat asked again is refused as `forbidden`; the next `take` is refused for good.
///
/// Expected behavior:
/// - the worker beats twice, settles nothing, and takes again;
/// - it says that it asks the beat again, and then that the attempt settles nothing since its beat was refused for good, by its reason and its class.
#[test]
fn a_beat_refused_for_good_after_the_work_ended_settles_nothing_and_says_so() {
    let desk = Desk::serving(None);
    by_call(
        &desk,
        vec![
            ("take", jobs(&[job("k1", "shop.brief@1", None, None, &[])])),
            ("take", ending()),
            ("beat", raw(b"")),
            ("beat", forbidden()),
        ],
    );
    let worker = Worker {
        pace: Pace {
            beat: Duration::from_millis(50),
            first_wait: Duration::from_millis(500),
            last_wait: Duration::from_millis(500),
        },
        ..Worker::default()
            .carry(kind("shop.brief@1", briefly))
            .server(&desk.address)
            .space("shop")
    };
    lines();

    let ended = refusal(ran(worker.serve(&told(&[]), pending::<()>())));

    assert_eq!(ended.reason(), "malformed");
    let names = calls(&desk)
        .into_iter()
        .map(|(name, _)| name)
        .collect::<Vec<_>>();
    assert_eq!(names, ["take", "beat", "beat", "take"]);
    assert_eq!(
        lines(),
        [
            "`beat` is refused as `server_unreachable`: asking again after 0.5 seconds, and again until it is answered".to_owned(),
            format!(
                "the attempt at {NAMED} settles nothing: its beat was refused for good, as `forbidden` of the class `refused`"
            ),
        ]
    );
}
