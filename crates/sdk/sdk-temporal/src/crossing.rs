// SPDX-License-Identifier: Apache-2.0
//! What an attempt gives, as it crosses Temporal, in the types of Temporal's library (Temporal runner §5): a result as the activity's result, and a failure as an application failure of Temporal's.
//!
//! Nothing of what crosses is validated here, as Temporal's library validates nothing: the runner alone does (Temporal runner §5).

use std::collections::HashMap;
use std::time::Duration;

use runs::{JSON_PLAIN, Settle, Settlement};
use serde_json::Value;
use temporalio_common::data_converters::RawValue;
use temporalio_common::error::ApplicationFailure;
use temporalio_common::protos::temporal::api::common::v1::Payload;
use temporalio_sdk::activities::ActivityError;

/// The key of a payload's metadata that names its encoding.
pub(crate) const ENCODING: &str = "encoding";

/// The longest wait before a next try that a failure crosses with, where the range of a protobuf `Duration`, a delay of Temporal's, ends: 315,576,000,000 seconds. A longer wait crosses as this most, since the next attempt's earliest instant is then the last instant either way (types §2.6).
pub(crate) const MOST_WAIT: Duration = Duration::from_hours(87_660_000);

/// Returns the activity's result that `settled` holds.
///
/// # Errors
///
/// The failure that `settled` holds, as an application failure of Temporal's: its type is the error's type, its message the error's message and its one detail the error's details, it is not to be tried again where the failure is not retryable, and its delay is the failure's wait, up to [`MOST_WAIT`].
pub(crate) fn crossed(settled: &Settle) -> Result<RawValue, ActivityError> {
    let failure = match &settled.settlement {
        Settlement::Result(result) => return Ok(raw(result)),
        Settlement::Failure(failure) => failure,
    };
    let details = (failure.error.details.clone()).map(|details| raw(&Value::Object(details)));
    let given = ApplicationFailure::builder(failure.error.message.clone())
        .type_name(failure.error.error_type.0.clone())
        .non_retryable(!failure.retryable)
        .maybe_next_retry_delay(failure.retry_after_seconds.map(|wait| wait.min(MOST_WAIT)))
        .maybe_details(details)
        .build();
    Err(ActivityError::Application(Box::new(given)))
}

/// Returns `value` as one JSON text in plain JSON.
fn raw(value: &Value) -> RawValue {
    RawValue::new(vec![Payload {
        metadata: HashMap::from([(ENCODING.to_owned(), JSON_PLAIN.to_vec())]),
        data: value.to_string().into_bytes(),
        ..Payload::default()
    }])
}

#[cfg(test)]
mod tests;
