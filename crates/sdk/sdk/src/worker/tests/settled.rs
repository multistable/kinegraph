// SPDX-License-Identifier: Apache-2.0
//! What a worker settles an attempt that fails with, as the test server receives it; the twin of the Python package's `test_worker_settled.py`.
//!
//! How a worker takes jobs, beats for them and settles a result is in `served.rs`; how one attempt makes its body, outside a worker, is in `tests/sdk/attempts.rs`.

use std::time::Duration;

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::json;

use super::desk::{Desk, answered};
use super::{Order, Slip, by_call, calls, ending, job, jobs, kind, order, served, take};
use crate::{Failed, Job, Retryable, StatedFailure, Worker};

/// When the payment desk opens again.
#[derive(Serialize, JsonSchema)]
struct Window {
    /// The hour at which it opens.
    #[serde(rename = "opensAt")]
    opens_at: String,
}

/// The payment desk is closed until it opens again.
const CLOSED: StatedFailure<Window> = StatedFailure::new(
    "shop.closed",
    "The payment desk is closed until it opens again.",
);

/// Finds the payment desk closed.
async fn closes(_job: Job, config: Order) -> Result<Slip, Failed> {
    let window = Window {
        opens_at: "09:00".to_owned(),
    };
    let closed = format!("closed for {} until nine", config.order_id);
    Err(CLOSED
        .failed_with(closed, Retryable::Yes, &window)
        .retry_after(Duration::from_millis(60_500)))
}

/// An attempt whose code fails with a failure that its kind states settles it, through a worker.
///
/// Scenario: a worker that carries `shop.close@1` is handed a job, whose code finds the desk closed, with when it opens and a wait; the settlement is answered `accepted`, and the next `take` is refused for good.
///
/// Expected behavior:
/// - the test server receives one settlement of the job's key and attempt, whose failure is of the type `shop.closed`, under the kind's namespace, with the code's message, its details as their type writes them, `retryable` and the wait;
/// - the worker takes again, and ends with the refusal.
#[test]
fn a_raised_stated_failure_is_settled_as_its_kind_states_it() {
    let desk = Desk::serving(None);
    by_call(
        &desk,
        vec![
            ("take", jobs(&[job("k1", "shop.close@1", None, None, &[])])),
            ("take", ending()),
            (
                "settle",
                answered(200, &json!({"verdict": "accepted"}), &[]),
            ),
        ],
    );

    let _ = served(
        &desk,
        Worker::default().carry(kind("shop.close@1", closes).failure(&CLOSED)),
        &[],
    );

    let failure = json!({
        "type": "shop.closed",
        "message": "closed for o1 until nine",
        "details": {"opensAt": "09:00"},
        "retryable": true,
        "retry_after_seconds": 60.5,
    });
    let settled = json!({"protocol": 1, "key": "k1", "attempt": 1, "failure": failure});
    let kinds = ["shop.close@1"];
    assert_eq!(
        calls(&desk),
        [
            take(1, 60, &kinds),
            ("settle".to_owned(), settled),
            take(1, 60, &kinds)
        ]
    );
}

/// An attempt whose configuration its kind's type refuses settles `config.violated`.
///
/// Scenario: a worker that carries `shop.order@1` is handed a job whose order is a number where the type takes a text; the settlement is answered `accepted`, and the next `take` is refused for good.
///
/// Expected behavior:
/// - the test server receives one settlement of the job's key and attempt, whose failure is `config.violated`, which no other attempt mends, with a message that names the kind, and details that are the violation: its place, what was expected and what was found;
/// - the worker takes again, and ends with the refusal.
#[test]
fn a_configuration_that_its_model_refuses_is_settled_as_violated() {
    let desk = Desk::serving(None);
    let handed = job(
        "k1",
        "shop.order@1",
        None,
        Some(json!({"order_id": 7})),
        &[],
    );
    by_call(
        &desk,
        vec![
            ("take", jobs(&[handed])),
            ("take", ending()),
            (
                "settle",
                answered(200, &json!({"verdict": "accepted"}), &[]),
            ),
        ],
    );

    let _ = served(&desk, Worker::default().carry(order()), &[]);

    let violation = json!({"at": "/order_id", "expected": "a string", "found": "number"});
    let failure = json!({
        "type": "config.violated",
        "message": "The configuration is refused by the type that `shop.order@1` takes: it expected a string at `/order_id`, and found number.",
        "details": violation,
        "retryable": false,
    });
    let settled = json!({"protocol": 1, "key": "k1", "attempt": 1, "failure": failure});
    let kinds = ["shop.order@1"];
    assert_eq!(
        calls(&desk),
        [
            take(1, 60, &kinds),
            ("settle".to_owned(), settled),
            take(1, 60, &kinds)
        ]
    );
}
