// SPDX-License-Identifier: Apache-2.0
//! How a worker takes jobs, beats for their attempts and settles them, against the test server; the twin of the Python package's `test_worker_served.py`.
//!
//! How a worker asks a refused call again, and which refusals end it, is in `refused.rs`, and what ends an attempt alone in `alone.rs`; what it refuses to start with, and where it finds its secrets, in `started.rs`; how a signal stops a program's worker in `tests/sdk/worker.rs`, but for the twin of `test_worker_stopped.py`'s stop while a beat waits, which stands here, since the wait that it stops is the library's pace, which the tests shorten. Each worker here ends where the test server refuses a `take` for good. Python's test of work that ends cancelled unasked has no twin: a handler's future cannot end cancelled by itself.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};

use super::desk::{Desk, Reply, answered, go_on, raw};
use super::given::{ran, told};
use super::{
    NAMED, QUICK, beat, by_call, calls, done, ending, job, jobs, kind, lines, order, plain,
    refusal, served, started, take, wait,
};
use crate::worker::attempting::Attempt;
use crate::worker::{NotRun, Pace};
use crate::{Failed, Job, Server, Worker};

use super::{Order, Slip};

/// A key of a result that a violation's place names, which no line of the worker may hold.
const DATA_KEY: &str = "a-key-of-the-data";

/// Returns the reply to a `settle` of the verdict given.
fn settled(reply: &Value) -> Reply {
    answered(200, reply, &[])
}

/// A worker asks for jobs of its kinds, does an attempt at each, and settles it.
///
/// Scenario: a worker that carries `shop.order@1` is handed one job, and the settlement is answered `accepted`, `ended`, `unknown` and `violated` in turn, the violation at a place that names a key of the result; the next `take` is refused for good.
///
/// Expected behavior:
/// - the `take` names an empty name, an empty build, the kinds, one job, and a hold of 60 seconds;
/// - the attempt is settled with what the handler gave, under the job's key and attempt;
/// - a settlement that did not pass is said, with what its violation expected and found but not its place, whose steps can be keys of the result, and the others are not said;
/// - the worker takes again, and ends with the refusal, carried whole.
#[test]
fn a_job_is_taken_done_and_settled() {
    let violated = json!({"verdict": "violated", "violation": {"at": format!("/by_line/{DATA_KEY}"), "expected": "a text", "found": "number"}});
    let said = format!(
        "the settlement of the attempt at {NAMED} did not pass, and the attempt failed: a text expected, and number found"
    );
    let rows = [
        (json!({"verdict": "accepted"}), Vec::new()),
        (json!({"verdict": "ended"}), Vec::new()),
        (json!({"verdict": "unknown"}), Vec::new()),
        (violated, vec![said]),
    ];
    for (reply, said) in rows {
        let desk = Desk::serving(None);
        let before = lines().len();
        by_call(
            &desk,
            vec![
                ("take", jobs(&[plain("k1")])),
                ("take", ending()),
                ("settle", settled(&reply)),
            ],
        );

        let ended = refusal(served(&desk, Worker::default().carry(order()), &[]));

        let result =
            json!({"protocol": 1, "key": "k1", "attempt": 1, "result": {"slip_id": "k1o1"}});
        let kinds = ["shop.order@1"];
        assert_eq!(
            calls(&desk),
            [
                take(1, 60, &kinds),
                ("settle".to_owned(), result),
                take(1, 60, &kinds)
            ],
            "{reply}"
        );
        let lines = lines().split_off(before);
        assert_eq!(lines, said, "{reply}");
        assert!(!lines.iter().any(|line| line.contains(DATA_KEY)));
        let details = json!({"at": "", "expected": "a take", "found": "object"});
        assert_eq!(
            (
                ended.class().name(),
                ended.reason(),
                &Value::Object(ended.details().clone())
            ),
            ("invalid_input", "malformed", &details)
        );
        assert_eq!(ended.fix(), "The malformed fix.");
        assert_eq!(
            NotRun::NotServed(ended).to_string(),
            "The malformed title. The malformed fix."
        );
    }
}

/// A beat answered `stop`, `unknown` or a verdict that this build does not know drops the work, which settles nothing (worker §3).
///
/// Scenario: a worker of one slot is handed a job whose work waits, its first beat is answered `go_on` and its second `stop`, then `unknown`, then `pause`, which a later build may add.
///
/// Expected behavior:
/// - the worker beats for the attempt by its key and number, and settles nothing;
/// - the work is dropped once, and the worker says why, of `pause` that this build does not know it;
/// - the next `take` is asked only once the work was dropped.
#[test]
fn an_attempt_that_its_beat_ends_is_cancelled_and_holds_its_slot_until_its_work_ends() {
    let rows = [
        ("stop", "`stop`"),
        ("unknown", "`unknown`"),
        ("pause", "`pause`, a verdict that this build does not know"),
    ];
    for (verdict, said) in rows {
        let desk = Desk::serving(None);
        let before = (lines().len(), done().1.len());
        by_call(
            &desk,
            vec![
                ("take", jobs(&[job("k1", "shop.wait@1", None, None, &[])])),
                ("take", ending()),
                ("beat", go_on()),
                ("beat", answered(200, &json!({"verdict": verdict}), &[])),
            ],
        );

        let _ = served(&desk, Worker::default().carry(wait()), &[]);

        let kinds = ["shop.wait@1"];
        assert_eq!(
            calls(&desk),
            [take(1, 60, &kinds), beat(), beat(), take(1, 60, &kinds)]
        );
        let dropped = done().1.split_off(before.1);
        assert_eq!(
            dropped
                .iter()
                .map(|(key, _)| key.as_str())
                .collect::<Vec<_>>(),
            ["k1"]
        );
        assert_eq!(
            lines().split_off(before.0),
            [format!(
                "the work of the attempt at {NAMED} is cancelled: its beat was answered {said}"
            )]
        );
        assert!(desk.asked().last().unwrap().at >= dropped[0].1);
    }
}

/// The work of an attempt whose deadline passes is dropped, and it settles nothing.
///
/// Scenario: a worker is handed a job whose work waits, with a deadline a fifth of a second after it is handed out, and each beat is answered `go_on`; the `take` is answered a fifth of a second late, as on a busy machine.
///
/// Expected behavior:
/// - nothing is settled, and the work is dropped once, for its deadline.
#[test]
fn an_attempt_past_its_deadline_is_cancelled() {
    let desk = Desk::serving(None);
    let handed = job("k1", "shop.wait@1", Some(super::instant(0.2)), None, &[]);
    let mut replies = vec![
        ("take", jobs(&[handed]).late(Duration::from_millis(200))),
        ("take", ending()),
    ];
    replies.extend((0..40).map(|_| ("beat", go_on())));
    by_call(&desk, replies);

    let _ = served(&desk, Worker::default().carry(wait()), &[]);

    assert!(!calls(&desk).iter().any(|(name, _)| name == "settle"));
    assert_eq!(done().1.len(), 1);
    assert_eq!(
        lines(),
        [format!(
            "the work of the attempt at {NAMED} is cancelled: its deadline passed"
        )]
    );
}

/// Waits, for a second at most, until a second attempt has started beside this one, and gives a slip of the job's key.
async fn pairs(job: Job, config: Order) -> Result<Slip, Failed> {
    started(job.key());
    let mut together = false;
    for _ in 0..100 {
        together = done().0.len() > 1;
        if together {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    Ok(Slip {
        slip_id: format!("{}{}{together}", job.key(), config.order_id),
    })
}

/// A worker asks for as many jobs as it has free slots, and does their attempts side by side.
///
/// Scenario: a worker of two slots is handed two jobs at once, whose work each ends once two have started, and its next `take` is refused for good once both are settled.
///
/// Expected behavior:
/// - its first `take` asks for two jobs;
/// - both attempts start before either ends, and each is settled.
#[test]
fn a_worker_of_two_slots_takes_two_jobs_and_does_them_at_once() {
    let desk = Desk::serving(None);
    let accepted = || answered(200, &json!({"verdict": "accepted"}), &[]);
    let handed = [
        job("k1", "shop.pair@1", None, None, &[]),
        job("k2", "shop.pair@1", None, None, &[]),
    ];
    by_call(
        &desk,
        vec![
            ("take", jobs(&handed)),
            ("take", ending().after("settle", 2)),
            ("settle", accepted()),
            ("settle", accepted()),
        ],
    );

    let _ = served(
        &desk,
        Worker::default()
            .carry(kind("shop.pair@1", pairs))
            .max_jobs(2),
        &[],
    );

    let asked = calls(&desk);
    assert_eq!(asked[0], take(2, 60, &["shop.pair@1"]));
    let mut slips = (asked.iter())
        .filter(|(name, _)| name == "settle")
        .map(|(_, body)| body["result"]["slip_id"].clone())
        .collect::<Vec<_>>();
    slips.sort_by_key(ToString::to_string);
    assert_eq!(slips, [json!("k1o1true"), json!("k2o1true")]);
}

/// A job of a kind that the worker does not carry is left to end as lost, and said.
///
/// Scenario: a worker that carries `shop.order@1` is handed a job of `shop.other@1`, of another kind, and one of `shop.order@2`, of another version.
///
/// Expected behavior:
/// - it neither beats for them nor settles them, and takes again;
/// - it says so of each, naming the attempt by its run, its node and its tag's SHA-256 alone.
#[test]
fn a_job_of_a_kind_that_the_worker_does_not_carry_is_said_and_not_settled() {
    let desk = Desk::serving(None);
    let handed = [
        job("k1", "shop.other@1", None, None, &[]),
        job("k2", "shop.order@2", None, None, &[]),
    ];
    by_call(&desk, vec![("take", jobs(&handed)), ("take", ending())]);

    let _ = served(&desk, Worker::default().carry(order()), &[]);

    let kinds = ["shop.order@1"];
    assert_eq!(calls(&desk), [take(1, 60, &kinds), take(1, 60, &kinds)]);
    let said = format!(
        "the job of the attempt at {NAMED} is of a kind that the worker does not carry: it settles nothing, and its attempt ends as lost"
    );
    assert_eq!(lines(), [said.clone(), said]);
}

/// A stop that arrives while a refused `beat` waits to be asked again settles nothing.
///
/// Scenario: a worker's attempt waits, its beat gets no reply, and the worker is stopped once it has said that it waits to ask again, as `run()` is by `SIGTERM`; it beats every twentieth of a second, and waits a second after a refusal.
///
/// Expected behavior:
/// - `serve` returns, at its stop, once the work has ended, before the beat would be asked again;
/// - the beat is not asked again, and nothing is settled;
/// - the worker says that it waits, and that the stop cancels the work.
#[test]
fn a_signal_stops_a_worker_whose_beat_waits_to_be_asked_again() {
    let desk = Desk::serving(None);
    by_call(
        &desk,
        vec![
            ("take", jobs(&[job("k1", "shop.wait@1", None, None, &[])])),
            ("beat", raw(b"")),
        ],
    );
    let worker = Worker {
        pace: Pace {
            beat: Duration::from_millis(50),
            first_wait: Duration::from_secs(1),
            last_wait: Duration::from_secs(1),
        },
        ..Worker::default()
            .carry(wait())
            .server(&desk.address)
            .space("shop")
    };
    // Stops once the worker says that it waits to ask the refused beat again, as the attempt that asked the beat ran, or after 3 seconds, so that a line never said fails the test below.
    let stop = async {
        let said = async {
            while lines().is_empty() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        let _ = tokio::time::timeout(Duration::from_secs(3), said).await;
    };
    lines();

    let ended = ran(async {
        let ended = worker.serve(&told(&[]), stop).await;
        // Read before the runtime is dropped, which would drop the work that it still held.
        let dropped = done().1.len();
        (ended, dropped)
    });

    assert!(ended.0.is_ok(), "{:?}", ended.0);
    assert_eq!(ended.1, 1, "the work had not ended where `serve` returned");
    let kinds = ["shop.wait@1"];
    assert_eq!(calls(&desk), [take(1, 60, &kinds), beat()]);
    let since = desk.asked()[1].at.elapsed();
    assert!(since < Duration::from_secs(1), "{since:?}");
    assert_eq!(
        lines(),
        [
            "`beat` is refused as `server_unreachable`: asking again after 1.0 seconds, and again until it is answered".to_owned(),
            format!("the work of the attempt at {NAMED} is cancelled: the worker stopped"),
        ]
    );
}

/// An attempt that the worker stops before its work was first polled says so, as one stopped later does.
///
/// Scenario: an attempt at a job of `shop.wait@1` is made, as the worker makes one where it takes the job, and dropped before it is first polled, as the worker's stop drops it.
///
/// Expected behavior:
/// - the worker says that the stop cancels the attempt's work;
/// - the work never started.
#[test]
fn an_attempt_stopped_before_its_work_was_first_polled_says_so() {
    let told = Server::told(Some("http://127.0.0.1:9"), Some("shop"), &told(&[])).unwrap();
    let handed: runs::Job =
        serde_json::from_value(job("k1", "shop.wait@1", None, None, &[])).unwrap();
    let attempt = Attempt {
        told: Arc::new(told),
        carried: Arc::new(wait()),
        secrets: None,
        pace: QUICK,
    };
    lines();

    drop(attempt.done(handed));

    assert_eq!(
        lines(),
        [format!(
            "the work of the attempt at {NAMED} is cancelled: the worker stopped"
        )]
    );
    assert_eq!(done().0, Vec::<String>::new());
}
