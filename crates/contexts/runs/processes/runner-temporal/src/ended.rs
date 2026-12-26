// SPDX-License-Identifier: Apache-2.0
//! How Temporal's library ended an activity, as the runner's own [`Outcome`] (Temporal runner §5), which `settled` then reads.

use std::time::Duration;

use temporalio_common::data_converters::RawValue;
use temporalio_common::protos::temporal::api::enums::v1::TimeoutType;
use temporalio_common::protos::temporal::api::failure::v1::failure::FailureInfo;
use temporalio_sdk::error::ActivityExecutionError;

use crate::crossing::encoded_of;
use crate::{ApplicationFailure, Encoded, Outcome, Timeout};

/// Returns how Temporal's library ended an activity, `ended`, as the runner's own plain value; none where it ended otherwise than by its result, an application failure, or one of the three limits.
pub(crate) fn outcome_of(ended: Result<RawValue, ActivityExecutionError>) -> Option<Outcome> {
    let error = match ended {
        Ok(result) => return Some(Outcome::Completed(one_of(&result))),
        Err(ActivityExecutionError::Failed(error)) => error,
        Err(_) => return None,
    };
    let cause = error.failure().cause.as_deref()?;
    match cause.failure_info.as_ref()? {
        FailureInfo::ApplicationFailureInfo(info) => {
            let details = info.details.as_ref().map(|details| {
                let payloads = details.payloads.iter();
                payloads.map(encoded_of).collect::<Vec<_>>()
            });
            let delay = info.next_retry_delay;
            Some(Outcome::Failed(ApplicationFailure {
                failure_type: info.r#type.clone(),
                message: cause.message.clone(),
                details: details.unwrap_or_default(),
                non_retryable: info.non_retryable,
                next_retry_delay: delay.and_then(|delay| Duration::try_from(delay).ok()),
            }))
        }
        FailureInfo::TimeoutFailureInfo(info) => {
            let timeout = match TimeoutType::try_from(info.timeout_type).ok()? {
                TimeoutType::ScheduleToStart => Timeout::ScheduleToStart,
                TimeoutType::StartToClose => Timeout::StartToClose,
                TimeoutType::Heartbeat => Timeout::Heartbeat,
                TimeoutType::Unspecified | TimeoutType::ScheduleToClose => return None,
            };
            Some(Outcome::TimedOut(timeout))
        }
        FailureInfo::CanceledFailureInfo(_)
        | FailureInfo::TerminatedFailureInfo(_)
        | FailureInfo::ServerFailureInfo(_)
        | FailureInfo::ResetWorkflowFailureInfo(_)
        | FailureInfo::ActivityFailureInfo(_)
        | FailureInfo::ChildWorkflowExecutionFailureInfo(_)
        | FailureInfo::NexusOperationExecutionFailureInfo(_)
        | FailureInfo::NexusHandlerFailureInfo(_) => None,
    }
}

/// Returns the one value of an activity's result, `result`, as the runner's own plain value; where it holds no payload or more than one, a value of no encoding, which is read as not plain JSON.
fn one_of(result: &RawValue) -> Encoded {
    match result.payloads.as_slice() {
        [one] => encoded_of(one),
        [] | [_, _, ..] => Encoded {
            encoding: Vec::new(),
            data: Vec::new(),
        },
    }
}
