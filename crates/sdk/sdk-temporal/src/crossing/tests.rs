// SPDX-License-Identifier: Apache-2.0
//! What an attempt's settlement crosses to Temporal as, each the twin of the test of its name in `python/kinegraph/tests/sdk/temporal/test_activity_crossed.py`. Each reads the failure that Temporal's library writes of what the activity ends with, by its default converter.

use std::num::NonZeroU32;
use std::time::Duration;

use runs::{JobKey, Settle, Settlement, duration_of};
use serde_json::{Value, json};
use temporalio_common::data_converters::{
    ActivitySerializationContext, DefaultFailureConverter, FailureConverter as _, PayloadConverter,
    SerializationContextData,
};
use temporalio_common::error::{OutgoingActivityError, OutgoingError};
use temporalio_common::protos::temporal::api::failure::v1::Failure;
use temporalio_common::protos::temporal::api::failure::v1::failure::FailureInfo;
use temporalio_sdk::activities::ActivityError;

use super::{MOST_WAIT, crossed};
use crate::given::payload;

/// Returns the body of an attempt that ended as `settlement` says, as an attempt's settlement is written.
fn settle(settlement: Value) -> Settle {
    Settle {
        key: JobKey("k1".to_owned()),
        attempt: NonZeroU32::MIN,
        settlement: serde_json::from_value(settlement).unwrap(),
    }
}

/// Returns the failure that Temporal is sent for the body `settled`.
fn sent(settled: &Settle) -> Failure {
    let Err(ActivityError::Application(failure)) = crossed(settled) else {
        panic!("the body holds a failure");
    };
    DefaultFailureConverter::new(false).to_failure(
        OutgoingError::Activity(OutgoingActivityError::Application(failure)),
        &PayloadConverter::default(),
        &SerializationContextData::Activity(ActivitySerializationContext::new()),
    )
}

/// A result crosses as one value in plain JSON (Temporal runner §5, §10).
///
/// Scenario: an attempt gives an object with a key out of the alphabet's order, a letter that is not ASCII's and a number with a fraction; and one gives `null`.
///
/// Expected behavior:
/// - each crosses as one payload, whose encoding is `json/plain` and whose data is the value as one JSON text.
#[test]
fn a_result_crosses_as_one_value_in_plain_json() {
    for (result, text) in [
        (
            json!({"slip": "clé", "id": 1.5}),
            r#"{"slip":"clé","id":1.5}"#,
        ),
        (Value::Null, "null"),
    ] {
        let given = crossed(&settle(json!({"result": result}))).unwrap();

        assert_eq!(given.payloads, [payload("json/plain", text)]);
    }
}

/// A failure crosses with its type, message, details, retryable and wait (Temporal runner §5).
///
/// Scenario: an attempt fails with `shop.busy`, not retryable, with details and a wait of two seconds and a half.
///
/// Expected behavior:
/// - its type and message are the failure's, and it is marked not to be tried again;
/// - its one detail is the details, one text in plain JSON;
/// - its delay before a next try is two seconds and 500,000,000 nanoseconds;
/// - it holds no cause and no stack.
#[test]
fn each_field_of_a_failure_crosses_as_temporal_s_application_failure() {
    let failure = sent(&settle(json!({"failure": {
        "type": "shop.busy",
        "message": "The desk is busy.",
        "details": {"opensAt": "9"},
        "retryable": false,
        "retry_after_seconds": 2.5,
    }})));

    assert_eq!(failure.message, "The desk is busy.");
    assert_eq!((failure.cause, failure.stack_trace), (None, String::new()));
    let Some(FailureInfo::ApplicationFailureInfo(info)) = failure.failure_info else {
        panic!("it is an application failure");
    };
    assert_eq!((&*info.r#type, info.non_retryable), ("shop.busy", true));
    let details = info.details.unwrap().payloads;
    assert_eq!(details, [payload("json/plain", r#"{"opensAt":"9"}"#)]);
    let delay = info.next_retry_delay.unwrap();
    assert_eq!((delay.seconds, delay.nanos), (2, 500_000_000));
}

/// A retryable failure with no details and no wait crosses with neither.
///
/// Scenario: an attempt fails with `shop.busy`, retryable, with no details and no wait.
///
/// Expected behavior:
/// - it may be tried again, and holds no detail and no delay.
#[test]
fn a_failure_with_nothing_more_crosses_with_nothing_more() {
    let failure = sent(&settle(json!({"failure": {
        "type": "shop.busy",
        "message": "m",
        "retryable": true,
    }})));

    let Some(FailureInfo::ApplicationFailureInfo(info)) = failure.failure_info else {
        panic!("it is an application failure");
    };
    assert!(!info.non_retryable);
    assert_eq!((info.details, info.next_retry_delay), (None, None));
}

/// A wait crosses as a delay, and one past the most that Temporal holds as that most.
///
/// Scenario: a failure states a wait of 0 seconds, of Temporal's most, of a second past it, of the most that a failure states (types §2.6), of half a second below Temporal's most, and of a second less a tenth of a nanosecond.
///
/// Expected behavior:
/// - a wait of 0 seconds crosses as a delay that is there, of 0 seconds;
/// - a wait up to the most crosses as it is, in seconds and nanoseconds, a fraction that rounds to a whole second as that second;
/// - a wait past it crosses as the most, 315,576,000,000 seconds.
#[test]
fn a_wait_crosses_as_a_delay_of_temporal_s_up_to_its_most() {
    let most = 315_576_000_000_i64;
    for (wait, delay) in [
        (0.0, (0, 0)),
        (315_576_000_000.0, (most, 0)),
        (315_576_000_001.0, (most, 0)),
        (9_007_199_254_740_991.0, (most, 0)),
        (315_575_999_999.5, (most - 1, 500_000_000)),
        (0.999_999_999_9, (1, 0)),
    ] {
        let mut settled = settle(json!({"failure": {
            "type": "shop.busy",
            "message": "m",
            "retryable": true,
        }}));
        if let Settlement::Failure(failure) = &mut settled.settlement {
            failure.retry_after_seconds = duration_of(wait);
        }

        let Some(FailureInfo::ApplicationFailureInfo(info)) = sent(&settled).failure_info else {
            panic!("it is an application failure");
        };
        let crossed = info.next_retry_delay.unwrap();
        assert_eq!((crossed.seconds, crossed.nanos), delay, "{wait}");
    }
    assert_eq!(MOST_WAIT, Duration::from_secs(most.unsigned_abs()));
}
