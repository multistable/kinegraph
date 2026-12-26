// SPDX-License-Identifier: Apache-2.0
//! What the runner takes of Temporal's outcome of an activity (Temporal runner §5): a completed activity's result and an application failure's failure, as the worker gave them; the engine's failure of each limit of Temporal's that ran out; and the case of what cannot be read.

use std::time::Duration;

use graphs::ErrorType;
use kinegraph_runner_temporal::{
    ApplicationFailure, Encoded, Outcome, Timeout, Unread, read, taken,
};
use runs::{Error, Failure, LimitFailure, MOST_AGREED, Settled, Settlement};
use serde_json::json;

use crate::{BINARY, encoded_as, plain};

/// Returns an application failure of the type `shop.busy`, with no detail, which may be tried again, and names no delay.
fn busy() -> ApplicationFailure {
    ApplicationFailure {
        failure_type: "shop.busy".to_owned(),
        message: "The shop is busy.".to_owned(),
        details: Vec::new(),
        non_retryable: false,
        next_retry_delay: None,
    }
}

/// Returns an application failure of the type `shop.busy` whose details are `details`.
fn with_details(details: Vec<Encoded>) -> Outcome {
    Outcome::Failed(ApplicationFailure { details, ..busy() })
}

/// Returns the failure that the worker gave of the type `shop.busy`, with `details`, `retryable`, and the wait `retry_after_seconds`.
fn busy_given(
    details: Option<serde_json::Map<String, serde_json::Value>>,
    retryable: Retryable,
    retry_after_seconds: Option<Duration>,
) -> Settled {
    Settled::Given(Settlement::Failure(Failure {
        error: Error {
            error_type: ErrorType("shop.busy".to_owned()),
            message: "The shop is busy.".to_owned(),
            details,
        },
        retryable: retryable == Retryable::Yes,
        retry_after_seconds,
    }))
}

/// Whether another attempt could help, as a row of the table says it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Retryable {
    /// Another attempt could help.
    Yes,
    /// Another attempt could not help.
    No,
}

/// Each limit of Temporal's that ran out is the failure past a limit that the engine makes: `SCHEDULE_TO_START` is `NoWorker`, `START_TO_CLOSE` is `TimedOut`, and `HEARTBEAT` is `Lost`.
///
/// Scenario: how an attempt settled is taken of an activity ended by each of the three limits.
///
/// Expected behavior:
/// - each names its row's failure past a limit;
/// - each settles as that failure, as `LimitFailure` makes it.
#[test]
fn each_timeout_is_the_failure_past_its_limit() {
    let rows = [
        (Timeout::ScheduleToStart, LimitFailure::NoWorker),
        (Timeout::StartToClose, LimitFailure::TimedOut),
        (Timeout::Heartbeat, LimitFailure::Lost),
    ];
    for (timeout, failure) in rows {
        assert_eq!(timeout.failure(), failure, "{timeout:?}");
        let taken = read(&Outcome::TimedOut(timeout));
        assert_eq!(taken, Ok(Settled::Made(failure.made())), "{timeout:?}");
    }
}

/// A completed activity gives its result, as the worker gave it.
///
/// Scenario: how an attempt settled is taken of activities completed with an object, with null, and with a list written with spaces around it.
///
/// Expected behavior:
/// - each is the result that the data holds, given and not made.
#[test]
fn a_completed_activity_gives_the_worker_s_result() {
    let rows = [
        (r#"{"refund_id":"r-1"}"#, json!({"refund_id": "r-1"})),
        ("null", json!(null)),
        (" [1, 2.5] ", json!([1, 2.5])),
    ];
    for (text, result) in rows {
        let taken = read(&Outcome::Completed(vec![plain(text)]));
        assert_eq!(
            taken,
            Ok(Settled::Given(Settlement::Result(result))),
            "{text}"
        );
    }
}

/// An application failure gives the worker's failure: its type, its message, its one detail as the error's details, `retryable` where it is not marked as not to be tried again, and its delay as `retry_after_seconds`.
///
/// Scenario: how an attempt settled is taken of application failures of the type `shop.busy`: with no detail; with one object; marked as not to be tried again; with a delay of 1.5 seconds; and with a delay of the most, 2^53 − 1 seconds.
///
/// Expected behavior:
/// - each is the failure that the worker gave, given and not made, as its row says.
#[test]
fn an_application_failure_gives_the_worker_s_failure() {
    let most = Duration::from_secs(MOST_AGREED);
    let order = json!({"order": "o-1"}).as_object().unwrap().clone();
    let rows = [
        (busy(), busy_given(None, Retryable::Yes, None)),
        (
            ApplicationFailure {
                details: vec![plain(r#"{"order":"o-1"}"#)],
                ..busy()
            },
            busy_given(Some(order), Retryable::Yes, None),
        ),
        (
            ApplicationFailure {
                non_retryable: true,
                ..busy()
            },
            busy_given(None, Retryable::No, None),
        ),
        (
            ApplicationFailure {
                next_retry_delay: Some(Duration::from_millis(1_500)),
                ..busy()
            },
            busy_given(None, Retryable::Yes, Some(Duration::from_millis(1_500))),
        ),
        (
            ApplicationFailure {
                next_retry_delay: Some(most),
                ..busy()
            },
            busy_given(None, Retryable::Yes, Some(most)),
        ),
    ];
    for (failure, given) in rows {
        let taken = read(&Outcome::Failed(failure.clone()));
        assert_eq!(taken, Ok(given), "{failure:?}");
    }
}

/// An outcome that cannot be read as a value or as a failure is unread, with its case.
///
/// Scenario: how an attempt settled is taken of a result that nests 300 lists deep, of a failure whose one detail nests 300 objects deep, of a result that is not plain JSON, of one that is not JSON, of one of no value and of one of two, of a failure whose one detail is not plain JSON, is not JSON, or is a list, of a failure with two details, of one whose type is not written as an error type, of one whose delay is a nanosecond past 2^53 − 1 seconds, and of a result and a failure's one detail that each name a key twice in an object.
///
/// Expected behavior:
/// - each is unread, with its row's case.
#[test]
fn an_outcome_that_cannot_be_read_is_unread_with_its_case() {
    let past = Duration::from_secs(MOST_AGREED) + Duration::from_nanos(1);
    let binary = encoded_as(BINARY, "1");
    let two = vec![plain("{}"), plain("{}")];
    let (array, object) = (deep_array(), deep_object());
    let rows = [
        (Outcome::Completed(vec![array]), Unread::TooDeep),
        (with_details(vec![object]), Unread::TooDeep),
        (
            Outcome::Completed(vec![binary.clone()]),
            Unread::NotPlainJson,
        ),
        (Outcome::Completed(vec![plain("{")]), Unread::NotJson),
        (Outcome::Completed(Vec::new()), Unread::NotOneValue),
        (Outcome::Completed(two.clone()), Unread::NotOneValue),
        (with_details(vec![binary]), Unread::NotPlainJson),
        (with_details(vec![plain("{")]), Unread::NotJson),
        (with_details(vec![plain("[1]")]), Unread::DetailNotAnObject),
        (with_details(two), Unread::DetailsPastOne),
        (not_a_type(), Unread::NotAnErrorType),
        (
            Outcome::Failed(ApplicationFailure {
                next_retry_delay: Some(past),
                ..busy()
            }),
            Unread::WaitPastTheMost,
        ),
        (
            Outcome::Completed(vec![twice_list()]),
            Unread::KeyNamedTwice,
        ),
        (with_details(vec![twice_object()]), Unread::KeyNamedTwice),
    ];
    for (outcome, unread) in rows {
        assert_eq!(read(&outcome), Err(unread), "{outcome:?}");
    }
}

/// Returns a failure whose type, `Shop.Busy`, is not written as an error type is: its parts are not lower-case.
fn not_a_type() -> Outcome {
    Outcome::Failed(ApplicationFailure {
        failure_type: "Shop.Busy".to_owned(),
        non_retryable: true,
        ..busy()
    })
}

/// Returns a value whose member `a` is a list whose one object names `k` twice, the second a text.
fn twice_list() -> Encoded {
    plain(r#"{"a": [{"k": 1, "k": "x"}]}"#)
}

/// Returns a value whose member `o` is an object that names `k` twice, the second null.
fn twice_object() -> Encoded {
    plain(r#"{"o": {"k": 1, "k": null}}"#)
}

/// Returns a value that nests 300 lists deep, deeper than a value read may.
fn deep_array() -> Encoded {
    plain(&format!("{}{}", "[".repeat(300), "]".repeat(300)))
}

/// Returns a value that nests 300 objects deep, deeper than a value read may, opened after a space.
fn deep_object() -> Encoded {
    plain(&format!(" {}1{}", r#"{"a":"#.repeat(300), "}".repeat(300)))
}

/// A row of [`unreadable`]: an outcome, the engine's error type of its attempt, and its violation's place, what it expected there and the kind of value found there.
type Row = (
    Outcome,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

/// What a violation expects of a value that nests too deep.
const NOT_TOO_DEEP: &str = "a value that nests no deeper than a value read may";

/// What a violation expects of a key that an object names twice.
const NAMED_ONCE: &str = "a key that its object names once";

/// Returns a result and a failure's one detail that nest too deep, as rows of [`unreadable`]: the result found as an array, the detail as an object.
fn too_deep() -> Vec<Row> {
    let failed = ApplicationFailure {
        details: vec![deep_object()],
        non_retryable: true,
        ..busy()
    };
    vec![
        (
            Outcome::Completed(vec![deep_array()]),
            "result.violated",
            "",
            NOT_TOO_DEEP,
            "array",
        ),
        (
            Outcome::Failed(failed),
            "failure.violated",
            "/details",
            NOT_TOO_DEEP,
            "object",
        ),
    ]
}

/// Returns a result and a failure's one detail that name a key twice, as rows of [`unreadable`]: each at the key, found as the value at its second naming.
fn named_twice() -> Vec<Row> {
    let failed = ApplicationFailure {
        details: vec![twice_object()],
        non_retryable: true,
        ..busy()
    };
    vec![
        (
            Outcome::Completed(vec![twice_list()]),
            "result.violated",
            "/a/0/k",
            NAMED_ONCE,
            "string",
        ),
        (
            Outcome::Failed(failed),
            "failure.violated",
            "/details/o/k",
            NAMED_ONCE,
            "null",
        ),
    ]
}

/// Returns the results that cannot be read but for their depth and their keys, as rows of [`unreadable`]: one that is not plain JSON, one that is not JSON, and none or two values, each of the whole result and found as missing.
fn unread_results() -> Vec<Row> {
    let whole = |values: Vec<Encoded>, expected| {
        (
            Outcome::Completed(values),
            "result.violated",
            "",
            expected,
            "missing",
        )
    };
    vec![
        whole(
            vec![encoded_as(BINARY, "1")],
            "a value encoded as json/plain",
        ),
        whole(vec![plain("{")], "one JSON text"),
        whole(Vec::new(), "one value"),
        whole(vec![plain("{}"), plain("{}")], "one value"),
    ]
}

/// Returns each outcome that cannot be read, with the engine's error type of its attempt, the place of its violation, what it expected there and the kind of value found there, the failures among them marked as not to be tried again.
fn unreadable() -> Vec<Row> {
    let past = Duration::from_secs(MOST_AGREED) + Duration::from_nanos(1);
    let failed = |failure: ApplicationFailure| {
        Outcome::Failed(ApplicationFailure {
            non_retryable: true,
            ..failure
        })
    };
    let detailed = |details: Vec<Encoded>| ApplicationFailure { details, ..busy() };
    let mut rows = too_deep();
    rows.extend(unread_results());
    rows.extend([
        (
            failed(detailed(vec![encoded_as(BINARY, "1")])),
            "failure.violated",
            "/details",
            "a value encoded as json/plain",
            "missing",
        ),
        (
            failed(detailed(vec![plain("{")])),
            "failure.violated",
            "/details",
            "one JSON text",
            "missing",
        ),
        (
            failed(detailed(vec![plain("[1]")])),
            "failure.violated",
            "/details",
            "an object",
            "array",
        ),
        (
            failed(detailed(vec![plain("{}"), plain("{}")])),
            "failure.violated",
            "/details",
            "one detail, or none",
            "array",
        ),
        (
            not_a_type(),
            "failure.violated",
            "/type",
            "an error type",
            "string",
        ),
        (
            failed(ApplicationFailure {
                next_retry_delay: Some(past),
                ..busy()
            }),
            "failure.violated",
            "/retry_after_seconds",
            "a wait of at most 9007199254740991 seconds",
            "number",
        ),
    ]);
    rows.extend(named_twice());
    rows
}

/// An outcome that cannot be read fails its attempt as the engine fails it: a result as `result.violated`, at a key that it names twice, found as the value at its second naming, and else of the whole result, found as an object or an array where it nests too deep and else missing; a failure as `failure.violated`, counted from the failure as it is written, at `/type`, at `/details`, at a key that its detail names twice under `/details`, or at `/retry_after_seconds`, which says of another attempt what the failure said.
///
/// Scenario: how an attempt settled is taken, through `taken`, of each outcome of `an_outcome_that_cannot_be_read_is_unread_with_its_case`, the failures among them marked as not to be tried again.
///
/// Expected behavior:
/// - each is a failure that the engine made, of its row's type, with a violation at its row's place, expecting what its row says and of its row's kind of value found, saying that it cannot be read;
/// - a `result.violated` allows another attempt, and a `failure.violated` does not, as the failure said.
#[test]
fn an_outcome_that_cannot_be_read_fails_its_attempt_as_violated() {
    for (outcome, error_type, at, expected, found) in unreadable() {
        let Settled::Made(made) = taken(&outcome) else {
            panic!("not made: {outcome:?}");
        };
        let failure = made.failure();
        assert_eq!(failure.error.error_type.0, error_type, "{outcome:?}");
        let details = failure.error.details.clone().unwrap();
        assert_eq!(
            (
                details["at"].as_str(),
                details["expected"].as_str(),
                details["found"].as_str()
            ),
            (Some(at), Some(expected), Some(found)),
            "{outcome:?}"
        );
        assert!(
            failure.error.message.contains("cannot be read"),
            "{outcome:?}"
        );
        assert_eq!(
            failure.retryable,
            error_type == "result.violated",
            "{outcome:?}"
        );
    }
}

/// A failure whose detail cannot be read fails its attempt as `failure.violated`, which says of another attempt what the failure said: that another attempt could help where the failure is not marked as not to be tried again, and its delay before a next attempt where the delay is within the most.
///
/// Scenario: how an attempt settled is taken, through `taken`, of failures of the type `shop.busy` whose one detail is not one JSON text: one that may be tried again and names no delay; and one marked as not to be tried again, with a delay of 1.5 seconds.
///
/// Expected behavior:
/// - each is a `failure.violated` that the engine made;
/// - the first allows another attempt and names no delay; the second allows none, and names the delay of 1.5 seconds.
///
/// It breaks where a `failure.violated` allows no other attempt and names no delay, whatever the failure said.
#[test]
fn a_violated_failure_says_of_another_attempt_what_the_failure_said() {
    let delay = Duration::from_millis(1_500);
    let unread = vec![plain("{")];
    let rows = [
        (
            ApplicationFailure {
                details: unread.clone(),
                ..busy()
            },
            true,
            None,
        ),
        (
            ApplicationFailure {
                details: unread,
                non_retryable: true,
                next_retry_delay: Some(delay),
                ..busy()
            },
            false,
            Some(delay),
        ),
    ];
    for (failure, retryable, retry_after_seconds) in rows {
        let Settled::Made(made) = taken(&Outcome::Failed(failure.clone())) else {
            panic!("not made: {failure:?}");
        };
        let made = made.failure();
        assert_eq!(made.error.error_type.0, "failure.violated", "{failure:?}");
        assert_eq!(
            (made.retryable, made.retry_after_seconds),
            (retryable, retry_after_seconds),
            "{failure:?}"
        );
    }
}
