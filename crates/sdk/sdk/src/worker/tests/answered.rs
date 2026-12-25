// SPDX-License-Identifier: Apache-2.0
//! How a worker reads what the server answers its calls at the edge of their form: an attempt numbered at the most of its number, and one past it; the twin of the Python package's `test_worker_answered.py`.
//!
//! How a worker takes jobs, beats for them and settles them is in `served.rs`; how it reads a job of another form in `started.rs`.

use serde_json::{Value, json};

use super::desk::{Desk, answered};
use super::{by_call, calls, ending, jobs, order, plain, refusal, served, take};
use crate::Worker;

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
    let accepted = answered(200, &json!({"verdict": "accepted"}), &[]);
    by_call(
        &desk,
        vec![
            ("take", jobs(&[handed.clone()])),
            ("take", ending()),
            ("settle", accepted),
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
