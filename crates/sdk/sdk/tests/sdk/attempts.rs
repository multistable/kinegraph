// SPDX-License-Identifier: Apache-2.0
//! The library's part of one attempt (worker §2, errors §3.1): what the attempt settles with where the code succeeds, gives back a failure of a stated type, panics anywhere, or gives what cannot be written, and where the configuration is not read.

use std::collections::BTreeMap;
use std::time::Duration;

use kinegraph_sdk::{Failed, Job, Retryable, StatedFailure, effect};
use runs::Failure;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::handed::{TRACE, handed};
use crate::shop::{Receipt, Refund, order, ready, refund};

/// Returns the body that an attempt of the kind given settles with, for the configuration given, reading no secret.
fn settled<C, O>(kind: &kinegraph_sdk::Effect<C, O>, config: &Value) -> Value
where
    C: Serialize + serde::de::DeserializeOwned + JsonSchema + Send + Sync + 'static,
    O: Serialize + JsonSchema + Send + Sync + 'static,
{
    let job = handed("shop.refund@1", config, &[]);
    serde_json::to_value(ready(kind.attempt(&job, None)).unwrap()).unwrap()
}

/// An attempt that succeeds settles the job's key and number with the handler's output, as serde writes it.
///
/// Scenario: the example kind is handed the first attempt at `k1`, ordering a refund of 500 cents of `o1`.
///
/// Expected behavior:
/// - the body is the protocol, the key, the attempt's number and the result `{"refund_id": "k1/o1"}`, and nothing else.
#[test]
fn an_attempt_that_succeeds_settles_its_result_as_the_port_writes_it() {
    let config = json!({"order_id": "o1", "cents": 500});

    let body = settled(&refund(), &config);

    assert_eq!(
        body,
        json!({"protocol": 1, "key": "k1", "attempt": 1, "result": {"refund_id": "k1/o1"}})
    );
}

/// Gives back the trace of its job, as its id.
async fn traces(job: Job, _config: Refund) -> Result<Receipt, Failed> {
    Ok(Receipt {
        refund_id: job.trace().unwrap_or("none").to_owned(),
    })
}

/// A handler is handed the job's key and the trace of its own attempt.
///
/// Scenario: a kind whose handler gives back its job's trace is handed an attempt under a trace.
///
/// Expected behavior:
/// - the result holds the attempt's trace.
#[test]
fn a_handler_is_handed_the_trace_of_its_own_attempt() {
    let kind = effect("shop.refund@1", "Refund.", traces).example(
        order(),
        Receipt {
            refund_id: "r".to_owned(),
        },
    );

    let body = settled(&kind, &json!({"order_id": "o1", "cents": 5}));

    assert_eq!(body["result"], json!({"refund_id": TRACE}));
}

/// When the payment desk opens again.
#[derive(Serialize, JsonSchema)]
struct Window {
    /// The hour at which it opens.
    #[serde(rename = "opensAt")]
    opens_at: String,
}

/// The payment desk is closed for the day.
const CLOSED: StatedFailure<Window> =
    StatedFailure::new("shop.closed", "The payment desk is closed for the day.");

/// What the desk kept, by bytes, which JSON writes no key of.
#[derive(Serialize, JsonSchema)]
struct Tally {
    /// The counts.
    counts: BTreeMap<Vec<u8>, u32>,
}

/// The payment desk lost count.
const LOST: StatedFailure<Tally> = StatedFailure::new("shop.lost", "The payment desk lost count.");

/// The payment desk is busy, with details that are no object.
const NUMBERED: StatedFailure<u32> =
    StatedFailure::new("shop.numbered", "The payment desk gave a number.");

/// Fails as the order's id says: closed, with its details and a wait; closed for ever, with the longest wait that a duration holds; lost, with details that cannot be written; numbered, with details that are no object; or panics.
async fn fails(_job: Job, config: Refund) -> Result<Receipt, Failed> {
    match config.order_id.as_str() {
        "closed" => Err(CLOSED
            .failed_with(
                "closed until nine",
                Retryable::Yes,
                &Window {
                    opens_at: "09:00".to_owned(),
                },
            )
            .retry_after(Duration::from_millis(1_500))),
        "forever" => Err(CLOSED
            .failed_with(
                "closed for ever",
                Retryable::Yes,
                &Window {
                    opens_at: "never".to_owned(),
                },
            )
            .retry_after(Duration::MAX)),
        "lost" => Err(LOST.failed_with(
            "lost",
            Retryable::No,
            &Tally {
                counts: BTreeMap::from([(vec![1], 1)]),
            },
        )),
        "numbered" => Err(NUMBERED.failed_with("numbered", Retryable::No, &7)),
        other => std::panic::panic_any(format!("no desk for {other}")),
    }
}

/// What the desk gives, by bytes, which JSON writes no key of.
#[derive(Serialize, JsonSchema)]
struct Counted {
    /// The counts.
    counts: BTreeMap<Vec<u8>, u32>,
}

/// Gives what JSON cannot write.
async fn counts(_job: Job, _config: Refund) -> Result<Counted, Failed> {
    Ok(Counted {
        counts: BTreeMap::from([(vec![1], 1)]),
    })
}

/// A failure that the handler gives back settles with its own error type, and what keeps the library from writing a body settles as a crash.
///
/// Scenario: a kind's handler fails as `shop.closed` with its details and a wait of 1.5 seconds; then with a wait of `Duration::MAX`, the longest that a duration holds, past the longest that a failure states; then with details that serde cannot write; then with details that are no object; then panics with a text that it formats; and another kind's handler gives an output that serde cannot write.
///
/// Expected behavior:
/// - the first settles as `shop.closed`, with its message, its details as written, `retryable` true and the wait in seconds;
/// - the second settles as `shop.closed` too, its wait held to the longest that a failure states and written as 2^53 − 1 seconds (types §2.6), which the format reads back as that wait;
/// - each of the others settles as `attempt.crashed`, which another attempt may mend, with a message that says why.
#[test]
fn a_failure_of_a_stated_type_settles_with_its_own_error_type_and_the_rest_as_a_crash() {
    let kind = effect("shop.refund@1", "Refund.", fails)
        .example(
            order(),
            Receipt {
                refund_id: "r".to_owned(),
            },
        )
        .failure(&CLOSED);
    let gives = effect("shop.refund@1", "Refund.", counts).example(
        order(),
        Counted {
            counts: BTreeMap::new(),
        },
    );
    let failure = |order_id: &str| {
        settled(&kind, &json!({"order_id": order_id, "cents": 5}))["failure"].clone()
    };

    let closed = failure("closed");

    assert_eq!(
        closed,
        json!({"type": "shop.closed", "message": "closed until nine", "details": {"opensAt": "09:00"}, "retryable": true, "retry_after_seconds": 1.5})
    );
    let forever = failure("forever");
    assert_eq!(
        forever,
        json!({"type": "shop.closed", "message": "closed for ever", "details": {"opensAt": "never"}, "retryable": true, "retry_after_seconds": 9_007_199_254_740_991.0})
    );
    let read: Failure = serde_json::from_value(forever).unwrap();
    assert_eq!(
        read.retry_after_seconds,
        Some(Duration::from_secs(9_007_199_254_740_991))
    );
    assert_eq!(
        [
            failure("lost"),
            failure("numbered"),
            failure("nowhere"),
            settled(&gives, &json!({"order_id": "o1", "cents": 5}))["failure"].clone()
        ],
        [
            json!({"type": "attempt.crashed", "message": "the details of `shop.lost` cannot be written as JSON: key must be a string", "retryable": true}),
            json!({"type": "attempt.crashed", "message": "the details of `shop.numbered` are written as JSON that is not an object, and an error's details are an object (errors §1)", "retryable": true}),
            json!({"type": "attempt.crashed", "message": "the kind's code panicked: no desk for nowhere", "retryable": true}),
            json!({"type": "attempt.crashed", "message": "what the kind's code gave cannot be written as JSON: key must be a string", "retryable": true}),
        ]
    );
}

/// A configuration that the handler's type does not read fails the attempt with `given.violated`, which says where and what, and runs no code.
///
/// Scenario: the example kind is handed a configuration whose `cents` is a text, then one with no `cents`, then one with a field that the type does not know.
///
/// Expected behavior:
/// - each settles as `given.violated`, which another attempt may mend, whose details are the violation: its position, counted from `given`, what was expected there, and the kind of what was found;
/// - its message names the kind and says the same.
#[test]
fn a_configuration_that_its_type_refuses_fails_the_attempt_with_its_violation() {
    let violated = |config: Value| settled(&refund(), &config)["failure"].clone();

    let texts = violated(json!({"order_id": "o1", "cents": "five hundred"}));

    assert_eq!(
        texts,
        json!({
            "type": "given.violated",
            "message": "The configuration is refused by the type that `shop.refund@1` takes: it expected u32 at `/config/cents`, and found string.",
            "details": {"at": "/config/cents", "expected": "u32", "found": "string"},
            "retryable": true
        })
    );
    assert_eq!(
        [
            violated(json!({"order_id": "o1"}))["details"].clone(),
            violated(json!({"order_id": "o1", "cents": 5, "tip": 1}))["details"].clone()
        ],
        [
            json!({"at": "/config/cents", "expected": "a value, which the field requires", "found": "missing"}),
            json!({"at": "/config/tip", "expected": "one of the fields `order_id`, `cents`, `note`", "found": "number"}),
        ]
    );
}

/// What a fragile call takes: an order, whose reader written by hand panics.
#[derive(Clone, Serialize, JsonSchema)]
struct Fragile {
    /// The order.
    order_id: String,
}

impl<'de> Deserialize<'de> for Fragile {
    fn deserialize<D: serde::Deserializer<'de>>(_deserializer: D) -> Result<Self, D::Error> {
        panic!("{}", "the reader fell over")
    }
}

/// What a fragile call gives: a receipt, whose writer written by hand unwraps none where the receipt's id does not open with `refund-`.
#[derive(Clone, JsonSchema)]
struct Brittle {
    /// The receipt.
    refund_id: String,
}

impl Serialize for Brittle {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let unprefixed = self.refund_id.strip_prefix("refund-").unwrap();
        serializer.serialize_str(unprefixed)
    }
}

/// Gives a receipt whose writer panics.
async fn brittle(_job: Job, _config: Refund) -> Result<Brittle, Failed> {
    Ok(Brittle {
        refund_id: "r".to_owned(),
    })
}

/// A panic anywhere in the kind's code settles as a crash: in the handler's own call, before it returns its work, in the reader of its configuration, and in the writer of its output.
///
/// Scenario: a kind whose handler panics with a text written as it stands before it returns its future; a kind whose configuration's reader, written by hand, panics with a text that it formats; and a kind whose output's writer, written by hand, unwraps none.
///
/// Expected behavior:
/// - each settles as `attempt.crashed`, which another attempt may mend, and its message says what the panic said, whether its payload is a text written as it stands or one that was formatted.
#[test]
fn a_panic_anywhere_in_the_kinds_code_settles_as_a_crash() {
    let falls = effect(
        "shop.refund@1",
        "Refund.",
        |_job: Job, _config: Refund| -> std::future::Ready<Result<Receipt, Failed>> {
            panic!("the desk fell over")
        },
    )
    .example(
        order(),
        Receipt {
            refund_id: "r".to_owned(),
        },
    );
    let reads = effect(
        "shop.refund@1",
        "Refund.",
        |_job: Job, config: Fragile| async move {
            Ok::<Receipt, Failed>(Receipt {
                refund_id: config.order_id,
            })
        },
    )
    .example(
        Fragile {
            order_id: "o1".to_owned(),
        },
        Receipt {
            refund_id: "r".to_owned(),
        },
    );
    let writes = effect("shop.refund@1", "Refund.", brittle).example(
        order(),
        Brittle {
            refund_id: "r".to_owned(),
        },
    );
    let config = json!({"order_id": "o1", "cents": 5});
    let crash = |said: &str| json!({"type": "attempt.crashed", "message": format!("the kind's code panicked: {said}"), "retryable": true});

    assert_eq!(
        [
            settled(&falls, &config)["failure"].clone(),
            settled(&reads, &config)["failure"].clone(),
            settled(&writes, &config)["failure"].clone(),
        ],
        [
            crash("the desk fell over"),
            crash("the reader fell over"),
            crash("called `Option::unwrap()` on a `None` value"),
        ]
    );
}

/// This build's library reads a filled configuration into the handler's type and does not hold it to the kind's schema, so a keyword that the type does not hold is not judged here.
///
/// Scenario: the example kind, whose schema states that `cents` is at least 1, which its type `u32` does not hold, is handed a refund of 0 cents.
///
/// Expected behavior:
/// - the attempt runs, and settles its result.
#[test]
fn a_configuration_is_held_to_what_its_type_reads_and_to_no_keyword_beyond() {
    let body = settled(&refund(), &json!({"order_id": "o1", "cents": 0}));

    assert_eq!(body["result"], json!({"refund_id": "k1/o1"}));
}
