// SPDX-License-Identifier: Apache-2.0
//! How Temporal's library ended an activity, as the runner's own [`Outcome`] (Temporal runner §5), which `read` then reads.

use std::time::Duration;

use temporalio_common::data_converters::RawValue;
use temporalio_common::protos::temporal::api::enums::v1::TimeoutType;
use temporalio_common::protos::temporal::api::failure::v1::failure::FailureInfo;
use temporalio_sdk::error::ActivityExecutionError;

use crate::crossing::{encoded_all, encoded_of};
use crate::{ApplicationFailure, Outcome, Timeout};

/// Returns how Temporal's library ended an activity, `ended`, as the runner's own plain value; none where it ended otherwise than by its result, an application failure, or one of the three limits.
pub(crate) fn outcome_of(ended: Result<RawValue, ActivityExecutionError>) -> Option<Outcome> {
    let error = match ended {
        Ok(result) => return Some(Outcome::Completed(encoded_all(&result))),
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

#[cfg(test)]
mod tests {
    use temporalio_common::data_converters::{
        ActivityExecutionDecodeHint, DataConverter, SerializationContextData,
    };
    use temporalio_common::protos::temporal::api::enums::v1::TimeoutType;
    use temporalio_common::protos::temporal::api::failure::v1::failure::FailureInfo;
    use temporalio_common::protos::temporal::api::failure::v1::{
        ActivityFailureInfo, Failure, TimeoutFailureInfo,
    };
    use temporalio_sdk::error::ActivityExecutionError;

    use super::outcome_of;
    use crate::{Outcome, Timeout};

    /// Returns what Temporal's library gives a program of an activity that Temporal ended past its limit `kind`: what the library reads of the failure of an activity whose cause is that timeout, as Temporal writes one.
    fn past(kind: TimeoutType) -> ActivityExecutionError {
        let timeout = TimeoutFailureInfo {
            timeout_type: kind.into(),
            ..TimeoutFailureInfo::default()
        };
        let cause = Failure {
            failure_info: Some(FailureInfo::TimeoutFailureInfo(timeout)),
            ..Failure::default()
        };
        let activity = ActivityFailureInfo::default();
        let failure = Failure {
            cause: Some(Box::new(cause)),
            failure_info: Some(FailureInfo::ActivityFailureInfo(activity)),
            ..Failure::default()
        };
        let hint = ActivityExecutionDecodeHint::new(false);
        (DataConverter::default())
            .to_error(&SerializationContextData::None, failure, hint)
            .unwrap()
    }

    /// Each of Temporal's kinds of timeout is taken as the limit that ran out, where it is one of the three that the runner gives an activity, and as no outcome where it is none of them (Temporal runner §5).
    ///
    /// Scenario: an activity ended past each kind of timeout that Temporal has, its failure read by Temporal's library as a program is given it.
    ///
    /// Expected behavior:
    /// - the kinds asked are all that Temporal has;
    /// - `SCHEDULE_TO_START`, `START_TO_CLOSE` and `HEARTBEAT` are each the runner's limit of that name;
    /// - a kind that is not said, and `SCHEDULE_TO_CLOSE`, a limit that the runner gives no activity, are no outcome.
    ///
    /// It breaks where one limit is taken for another, as an attempt that no worker started for one past its deadline, and where a kind is taken that the runner gave no limit of.
    #[test]
    fn each_kind_of_timeout_is_taken_as_the_limit_that_ran_out() {
        let rows = [
            (TimeoutType::Unspecified, None),
            (TimeoutType::StartToClose, Some(Timeout::StartToClose)),
            (TimeoutType::ScheduleToStart, Some(Timeout::ScheduleToStart)),
            (TimeoutType::ScheduleToClose, None),
            (TimeoutType::Heartbeat, Some(Timeout::Heartbeat)),
        ];
        let every: Vec<TimeoutType> = (0..)
            .map_while(|number| TimeoutType::try_from(number).ok())
            .collect();
        assert_eq!(rows.map(|(kind, _)| kind).as_slice(), every);
        for (kind, limit) in rows {
            let outcome = outcome_of(Err(past(kind)));
            assert_eq!(outcome, limit.map(Outcome::TimedOut), "{kind:?}");
        }
    }
}
