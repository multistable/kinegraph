// SPDX-License-Identifier: Apache-2.0
//! How a worker reads what the server answers its calls at the edge of their form: an attempt numbered at the most of its number, and one past it; a job whose deadline names no instant; a verdict of `settle`, and a kind of value found, that a later build adds; and a reply whose verdict is known and that is not in that verdict's form, and one whose `verdict` is no text; the twin of the Python package's `test_worker_answered.py`.
//!
//! How a worker takes jobs, beats for them and settles them is in `served.rs`; how it reads a job of another form in `started.rs`.

use serde_json::{Value, json};

use super::desk::{Desk, Reply, answered, go_on};
use super::replies::accepted;
use super::{
    NAMED, by_call, calls, done, ending, job, jobs, kind, lines, order, plain, refusal, served,
    started, take, wait,
};
use super::{Order, Slip};
use crate::{Failed, Job, Refused, Worker};

/// Returns the names of the calls that a worker of `shop.order@1` asks, the lines that it says and the refusal that it ends with, where its one job's settlement is answered with the reply given.
fn settled_with(reply: Reply) -> (Vec<String>, Vec<String>, Refused) {
    let desk = Desk::serving(None);
    let before = lines().len();
    by_call(
        &desk,
        vec![
            ("take", jobs(&[plain("k1")])),
            ("take", ending()),
            ("settle", reply),
        ],
    );

    let ended = refusal(served(&desk, Worker::default().carry(order()), &[]));

    let names = calls(&desk).into_iter().map(|(name, _)| name).collect();
    (names, lines().split_off(before), ended)
}

/// A job numbered at the most of an attempt's number is done and settled with that number, and one numbered past it ends the worker as a reply that is not read.
///
/// Scenario: a worker that carries `shop.order@1` is handed the job `k1` at the attempt 4294967295, whose settlement is answered `accepted`, and the next `take` is refused for good; then another worker is handed it at the attempt 4294967296, which the schema of `take`'s reply refuses, so the test server serves that reply unjudged.
///
/// Expected behavior:
/// - the first settles the attempt at 4294967295 with what the handler gave, and takes again;
/// - the second ends with the refusal of a reply that is not read, whose status is 200, and settles nothing.
#[test]
fn a_job_numbered_at_the_most_is_done_and_one_past_it_ends_the_worker() {
    let most = u32::MAX;
    let mut handed = plain("k1");
    handed["attempt"] = json!(most);
    let desk = Desk::serving(None);
    by_call(
        &desk,
        vec![
            ("take", jobs(&[handed.clone()])),
            ("take", ending()),
            ("settle", accepted()),
        ],
    );

    let ended = refusal(served(&desk, Worker::default().carry(order()), &[]));

    assert_eq!(ended.reason(), "malformed");
    let result =
        json!({"protocol": 1, "key": "k1", "attempt": most, "result": {"slip_id": "k1o1"}});
    let kinds = ["shop.order@1"];
    assert_eq!(
        calls(&desk),
        [
            take(1, 60, &kinds),
            ("settle".to_owned(), result),
            take(1, 60, &kinds)
        ]
    );

    handed["attempt"] = json!(u64::from(most) + 1);
    let desk = Desk::serving(None);
    by_call(&desk, vec![("take", jobs(&[handed]).unjudged())]);

    let ended = refusal(served(&desk, Worker::default().carry(order()), &[]));

    assert_eq!(
        (ended.reason(), Value::Object(ended.details().clone())),
        ("reply_unread", json!({"status": 200}))
    );
    let asked: Vec<String> = calls(&desk).into_iter().map(|(name, _)| name).collect();
    assert_eq!(asked, ["take"]);
}

/// A `take` reply that holds a job whose deadline names no instant is a reply that is not read: every deadline of a reply is read as the reply is read, before any job of it starts (the laws of `crate::worker`), as the Python package reads it.
///
/// Scenario: a worker that carries `shop.order@1` is handed two jobs in one reply, the second's deadline `2026-13-01T00:00:00Z`, which has an instant's form and names a thirteenth month; a settlement would be accepted, and a `take` after it refused for good.
///
/// Expected behavior:
/// - the worker ends with the refusal of a reply that is not read, whose status is 200;
/// - no job's work starts, and nothing is beaten or settled.
#[test]
fn a_job_whose_deadline_names_no_instant_ends_the_worker_as_a_reply_not_read() {
    let mut named_none = plain("k2");
    named_none["deadline"] = json!("2026-13-01T00:00:00Z");
    let desk = Desk::serving(None);
    by_call(
        &desk,
        vec![
            ("take", jobs(&[plain("k1"), named_none])),
            ("take", ending()),
            ("settle", accepted()),
            ("settle", accepted()),
        ],
    );

    let ended = refusal(served(
        &desk,
        Worker::default().carry(kind("shop.order@1", records)),
        &[],
    ));

    assert_eq!(
        (ended.reason(), Value::Object(ended.details().clone())),
        ("reply_unread", json!({"status": 200}))
    );
    assert_eq!(done().0, Vec::<String>::new());
    let asked: Vec<String> = calls(&desk).into_iter().map(|(name, _)| name).collect();
    assert_eq!(asked, ["take"]);
}

/// Records that the job's work started, and gives a slip of the job's key and the order.
async fn records(job: Job, config: Order) -> Result<Slip, Failed> {
    started(job.key());
    Ok(Slip {
        slip_id: format!("{}{}", job.key(), config.order_id),
    })
}

/// A settlement answered with a verdict that this build does not know does nothing more for the attempt, as `accepted` does, and the worker goes on (worker §3).
///
/// Scenario: a worker that carries `shop.order@1` is handed one job, whose settlement is answered `pause`, a verdict that a later build may add, beside a violation; the next `take` is refused for good.
///
/// Expected behavior:
/// - the worker says nothing of the attempt, takes again, and ends with the refusal of that `take`.
#[test]
fn a_settlement_answered_with_a_later_verdict_ends_nothing_more_and_the_worker_goes_on() {
    let violation = json!({"at": "/slip_id", "expected": "a text", "found": "number"});
    let later = json!({"verdict": "pause", "violation": violation});

    let (names, said, ended) = settled_with(answered(200, &later, &[]));

    assert_eq!(names, ["take", "settle", "take"]);
    assert_eq!(said, Vec::<String>::new());
    assert_eq!(ended.reason(), "malformed");
}

/// A violation with a member more and a kind of value found that a later build adds is said with its word.
///
/// Scenario: a worker that carries `shop.order@1` is handed one job, whose settlement is answered `violated`, with a violation that holds a member `later` and found `date`; the next `take` is refused for good.
///
/// Expected behavior:
/// - the worker says that the settlement did not pass, with what was expected and `date` found, takes again, and ends with the refusal of that `take`.
#[test]
fn a_violation_with_a_member_more_and_a_later_found_is_said_with_its_word() {
    let violation = json!({"at": "/slip_id", "expected": "a text", "found": "date", "later": 1});
    let violated = json!({"verdict": "violated", "violation": violation});

    let (names, said, ended) = settled_with(answered(200, &violated, &[]));

    assert_eq!(names, ["take", "settle", "take"]);
    assert_eq!(
        said,
        [format!(
            "the settlement of the attempt at {NAMED} did not pass, and the attempt failed: a text expected, and date found"
        )]
    );
    assert_eq!(ended.reason(), "malformed");
}

/// A settlement answered `violated` with no violation, or with one that is not in its form, is a reply that is not read, and ends nothing but its attempt, as a settlement refused for good does: the verdict is one that this build knows (worker §3).
///
/// Scenario: a worker that carries `shop.order@1` is handed one job, whose settlement is answered `violated` with no violation, and then with a violation whose place is `key`, which is no pointer; the schema of `settle`'s reply refuses both, so the test server serves them unjudged; the next `take` is refused for good.
///
/// Expected behavior:
/// - the worker says once that the settlement was refused for good, as a reply not read, whose class is `generic`;
/// - it takes again, and ends with the refusal of that `take`.
#[test]
fn a_settlement_answered_violated_with_no_violation_ends_nothing_but_its_attempt() {
    let violation = json!({"at": "key", "expected": "a text", "found": "number"});
    for reply in [
        json!({"verdict": "violated"}),
        json!({"verdict": "violated", "violation": violation}),
    ] {
        let (names, said, ended) = settled_with(answered(200, &reply, &[]).unjudged());

        assert_eq!(names, ["take", "settle", "take"], "{reply}");
        assert_eq!(
            said,
            [format!(
                "the settlement of the attempt at {NAMED} was refused for good, as `reply_unread` of the class `generic`: nothing more is done for the attempt"
            )],
            "{reply}"
        );
        assert_eq!(ended.reason(), "malformed", "{reply}");
    }
}

/// A beat answered with a reply whose `verdict` is no text is a reply that is not read: it drops the work of its attempt alone, which settles nothing, and the worker goes on; no later word is anything but a text.
///
/// Scenario: a worker of one slot is handed a job whose work waits, and its beat is answered with a reply whose `verdict` is 1, which the schema of `beat`'s reply refuses, so the test server serves it unjudged; the next `take` is refused for good.
///
/// Expected behavior:
/// - the work is dropped, and the worker says that its beat was refused for good, as a reply not read, whose class is `generic`;
/// - the worker settles nothing, takes again, and ends with the refusal of that `take`.
#[test]
fn a_beat_answered_with_no_text_cancels_the_work_and_the_worker_goes_on() {
    let desk = Desk::serving(None);
    let before = lines().len();
    let no_text = answered(200, &json!({"verdict": 1}), &[]).unjudged();
    by_call(
        &desk,
        vec![
            ("take", jobs(&[job("k1", "shop.wait@1", None, None, &[])])),
            ("take", ending()),
            ("beat", go_on()),
            ("beat", no_text),
        ],
    );

    let ended = refusal(served(&desk, Worker::default().carry(wait()), &[]));

    assert_eq!(ended.reason(), "malformed");
    let names: Vec<String> = calls(&desk).into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["take", "beat", "beat", "take"]);
    assert_eq!(
        lines().split_off(before),
        [format!(
            "the work of the attempt at {NAMED} is cancelled: its beat was refused for good, as `reply_unread` of the class `generic`"
        )]
    );
}

/// A settlement answered with a reply whose `verdict` is no text is a reply that is not read: nothing more is done for its attempt, as for a settlement refused for good, and the worker goes on; no later word is anything but a text.
///
/// Scenario: a worker that carries `shop.order@1` is handed one job, whose settlement is answered with a reply whose `verdict` is 1, which the schema of `settle`'s reply refuses, so the test server serves it unjudged; the next `take` is refused for good.
///
/// Expected behavior:
/// - the worker says once that the settlement was refused for good, as a reply not read, whose class is `generic`;
/// - it takes again, and ends with the refusal of that `take`.
#[test]
fn a_settlement_answered_with_no_text_ends_nothing_more_and_the_worker_goes_on() {
    let no_text = answered(200, &json!({"verdict": 1}), &[]).unjudged();

    let (names, said, ended) = settled_with(no_text);

    assert_eq!(names, ["take", "settle", "take"]);
    assert_eq!(
        said,
        [format!(
            "the settlement of the attempt at {NAMED} was refused for good, as `reply_unread` of the class `generic`: nothing more is done for the attempt"
        )]
    );
    assert_eq!(ended.reason(), "malformed");
}
