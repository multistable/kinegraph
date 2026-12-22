// SPDX-License-Identifier: Apache-2.0
//! An attempt that settles (machine §5.3, errors §4): a result held to the schema of `main`, a failure held to what its kind states, and another attempt after its wait, or the firing's end.

use std::num::NonZeroU32;
use std::time::Duration;

use check::Graph;
use graphs::{EngineErrorType, ErrorType, Name};
use kinegraph_machine::{Step, attempt_key, job_key, root_tag};
use runs::{
    Attempt, Error, Failure, Instant, Occurrence, Reached, RunId, Settlement, State, Status, Taken,
    Token, TokenId,
};
use serde_json::{Map, Value, json};

use crate::effects::{failed_with, reached, refund, refunding, runs};
use crate::{graph_beside, now, started, step, step_at};

/// Returns the graph of `refunding`, whose `order_id` is `"o1"`, an expression, and whose node writes `more` beside its `with`, beside the manifest of `shop.refund`.
fn refunds(more: &Value) -> Graph {
    graph_beside(
        &refunding(&json!({"order_id": {"$expr": "\"o1\""}}), more),
        &[refund()],
    )
}

/// Returns the state of the run of `graph` once it has started.
fn begun(graph: &Graph) -> State {
    step(graph, None, &started("start", json!({})))
        .unwrap()
        .state
}

/// Returns the `attempt_settled` of the attempt numbered `number` at `refund`'s job, with `settlement`.
fn settled(number: u32, settlement: Settlement) -> Occurrence {
    let job = job_key(
        &RunId("r1".to_owned()),
        &Name("refund".to_owned()),
        &root_tag(),
    );
    Occurrence::AttemptSettled {
        key: attempt_key(&job, NonZeroU32::new(number).unwrap()),
        settlement,
    }
}

/// What a failure says of another attempt: that it could help, that it could help after the wait that it names, or that it could not.
#[derive(Clone, Copy)]
enum Again {
    May,
    After(Duration),
    MayNot,
}

/// Returns a failure of `error_type`, with `details` where they are an object, that says of another attempt what `again` says.
fn failure(error_type: &str, details: &Value, again: Again) -> Settlement {
    let (retryable, retry_after_seconds) = match again {
        Again::May => (true, None),
        Again::After(wait) => (true, Some(wait)),
        Again::MayNot => (false, None),
    };
    Settlement::Failure(Failure {
        error: Error {
            error_type: ErrorType(error_type.to_owned()),
            message: "It failed.".to_owned(),
            details: details.as_object().cloned(),
        },
        retryable,
        retry_after_seconds,
    })
}

/// Returns `details` as an error holds them.
fn object(details: &Value) -> Option<Map<String, Value>> {
    details.as_object().cloned()
}

/// A result that passes the schema of `main` succeeds the firing, which emits it on `main`; its job closes, the attempt's key is taken, and what follows fires (machine §5.3).
///
/// Scenario: a run of `refunding` starts; attempt 1 settles with `{"refund_id": "r1"}`.
///
/// Expected behavior:
/// - `refund` succeeds on `main` and emits the result; `after` emits `{"value": {"refund_id": "r1"}}`;
/// - no job is open, the attempt's key is taken, and the run completes.
#[test]
fn a_result_that_passes_succeeds_the_firing_and_emits_it_on_main() {
    let graph = refunds(&json!({}));
    let state = begun(&graph);
    let result = json!({"refund_id": "r1"});
    let made = step(
        &graph,
        Some(&state),
        &settled(1, Settlement::Result(result.clone())),
    )
    .unwrap();
    assert!(matches!(
        reached(&made.state, "refund"),
        Reached::Succeeded { active: _ }
    ));
    assert!(made.state.tokens.contains(&Token {
        id: TokenId::Firing,
        node: Name("refund".to_owned()),
        port: Name::main(),
        tag: root_tag(),
        payload: result,
    }));
    let after = made
        .state
        .tokens
        .iter()
        .find(|token| token.node.0 == "after");
    assert_eq!(
        after.map(|token| &token.payload),
        Some(&json!({"value": {"refund_id": "r1"}}))
    );
    assert!(made.state.jobs.is_empty());
    let Occurrence::AttemptSettled { key, settlement: _ } =
        settled(1, Settlement::Result(json!({})))
    else {
        panic!("a settlement");
    };
    assert!(made.state.taken.contains(&Taken::AttemptSettled { key }));
    assert_eq!(made.state.status, Status::Completed);
}

/// A settlement is judged against what the kind states: a result against the schema of `main`, and a failure against its stated failures and the four that a library or a provider makes, each with the `details` that its row states (types §2.5, errors §3.1, §4).
///
/// Scenario: runs of `refunding` whose node says `retry: {"attempts": 1}`, so that the first failed attempt fails the firing; attempt 1 settles with, in turn: a result with no `refund_id`; `shop.busy` with no `details`; `shop.busy` with `details`; `shop.refused` with `{"reason": "closed"}`; `shop.refused` with `{"reason": 5}`; `shop.refused` with no `details`; `shop.lost`, which the kind does not state; `attempt.crashed`; `secret.not_found` with `{"name": "k", "what": "file"}`; `connection.not_found` with `{"name": 5}`; and `config.violated` with a violation.
///
/// Expected behavior:
/// - the result fails `refund` with `result.violated`, at `/refund_id`, expecting `"required": ["refund_id"]`, with `missing` found;
/// - a failure that passes fails it with its own error: `shop.busy`, `shop.refused` with its `details`, `attempt.crashed`, `secret.not_found` and `config.violated`;
/// - one that does not fails it with `failure.violated`: `shop.busy` with `details` at `/details`, expecting `"false": false`; `shop.refused` at `/details/reason`, expecting `"type": "string"`, and with no `details` at `/details`, expecting `"required": ["details"]`; `shop.lost` at `/type`, expecting the six types that may stand there; and `connection.not_found` at `/details/name`.
#[test]
fn a_settlement_is_judged_against_what_its_kind_states() {
    let violation = json!({"at": "/cents", "expected": "\"minimum\": 1", "found": "number"});
    let violated = |at: &str, expected: &str, found: &str| {
        (
            EngineErrorType::FailureViolated.error_type(),
            object(&json!({"at": at, "expected": expected, "found": found})),
        )
    };
    let own =
        |error_type: &str, details: &Value| (ErrorType(error_type.to_owned()), object(details));
    let types = "\"enum\": [\"shop.busy\",\"shop.refused\",\"attempt.crashed\",\"secret.not_found\",\"connection.not_found\",\"config.violated\"]";
    let cases = [
        (
            Settlement::Result(json!({"id": "r1"})),
            (
                EngineErrorType::ResultViolated.error_type(),
                object(
                    &json!({"at": "/refund_id", "expected": "\"required\": [\"refund_id\"]", "found": "missing"}),
                ),
            ),
        ),
        (
            failure("shop.busy", &Value::Null, Again::May),
            own("shop.busy", &Value::Null),
        ),
        (
            failure("shop.busy", &json!({"why": 1}), Again::May),
            violated("/details", "\"false\": false", "object"),
        ),
        (
            failure("shop.refused", &json!({"reason": "closed"}), Again::May),
            own("shop.refused", &json!({"reason": "closed"})),
        ),
        (
            failure("shop.refused", &json!({"reason": 5}), Again::May),
            violated("/details/reason", "\"type\": \"string\"", "number"),
        ),
        (
            failure("shop.refused", &Value::Null, Again::May),
            violated("/details", "\"required\": [\"details\"]", "missing"),
        ),
        (
            failure("shop.lost", &Value::Null, Again::May),
            violated("/type", types, "string"),
        ),
        (
            failure("attempt.crashed", &Value::Null, Again::May),
            own("attempt.crashed", &Value::Null),
        ),
        (
            failure(
                "secret.not_found",
                &json!({"name": "k", "what": "file"}),
                Again::MayNot,
            ),
            own("secret.not_found", &json!({"name": "k", "what": "file"})),
        ),
        (
            failure("connection.not_found", &json!({"name": 5}), Again::MayNot),
            violated("/details/name", "\"type\": \"string\"", "number"),
        ),
        (
            failure("config.violated", &violation, Again::MayNot),
            own("config.violated", &violation),
        ),
    ];
    let graph = refunds(&json!({"retry": {"attempts": 1}}));
    let state = begun(&graph);
    for (settlement, (error_type, details)) in cases {
        let made = step(&graph, Some(&state), &settled(1, settlement)).unwrap();
        assert_eq!(failed_with(&made.state, "refund"), (error_type, details));
        assert_eq!(runs(&made), Vec::<&Attempt>::new());
        assert!(made.state.jobs.is_empty());
        assert_eq!(made.state.status, Status::Failed);
    }
}

/// After a failed attempt another is asked for under the job's key where the failure allows one and fewer than `attempts` were made, not before its wait: `first_seconds` before the second, `factor` times longer before each after, or the wait that the failure names where it is longer (machine §5.3, errors §3.1).
///
/// Scenario: `refund` tries three times, the second a second and a half after the first and twice that before the third. Attempt 1 fails with a `shop.busy` that may be tried again, an hour after the start; attempt 2, an hour later, with one that names a wait of 1 second and, apart, with one that names 10 seconds; attempt 3 with one more. Apart: attempt 1 fails with a `shop.busy` that may not be tried again; with a result that does not pass; and with a failure that does not pass and says another attempt could help, and with one that says it could not.
///
/// Expected behavior:
/// - after attempt 1, the step asks `run` for attempt 2 of the same job, given the same configuration, not before 1.5 s after its instant; after attempt 2, for attempt 3, not before 3 s after its instant where the failure named 1 s, and 10 s after where it named 10 s, which is longer; after attempt 3 the firing fails with its error, as `attempts` were made;
/// - the job stays open, with its newest attempt, until then;
/// - a failure that may not be tried again fails the firing at once; a result that does not pass is tried again, and a failure that does not pass is tried again as it said.
#[test]
fn another_attempt_follows_a_failure_that_allows_one_after_its_wait() {
    let graph = refunds(&json!({}));
    let state = begun(&graph);
    let hour = |hours: u64| now().later_by(Duration::from_hours(hours));
    let busy = |again| failure("shop.busy", &Value::Null, again);
    let first = step_at(&graph, Some(&state), &settled(1, busy(Again::May)), hour(1)).unwrap();
    let asked = runs(&first);
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].attempt.get(), 2);
    assert_eq!(
        asked[0].key,
        attempt_key(&asked[0].job, NonZeroU32::new(2).unwrap())
    );
    assert_eq!(asked[0].config, state.jobs.values().next().unwrap().config);
    assert_eq!(
        asked[0].not_before,
        hour(1).later_by(Duration::from_millis(1_500))
    );
    assert_eq!(
        first
            .state
            .jobs
            .values()
            .next()
            .map(|open| open.attempt.get()),
        Some(2)
    );
    assert_eq!(reached(&first.state, "refund"), &Reached::Running);
    let after_second = |again| {
        let made = step_at(
            &graph,
            Some(&first.state),
            &settled(2, busy(again)),
            hour(2),
        )
        .unwrap();
        let asked: Vec<_> = (runs(&made).iter())
            .map(|run| (run.attempt.get(), run.not_before))
            .collect();
        (asked, made.state)
    };
    let (asked, _) = after_second(Again::After(Duration::from_secs(1)));
    assert_eq!(asked, vec![(3, hour(2).later_by(Duration::from_secs(3)))]);
    let (asked, second) = after_second(Again::After(Duration::from_secs(10)));
    assert_eq!(asked, vec![(3, hour(2).later_by(Duration::from_secs(10)))]);
    let third = step_at(
        &graph,
        Some(&second),
        &settled(3, busy(Again::May)),
        hour(3),
    )
    .unwrap();
    assert_eq!(runs(&third), Vec::<&Attempt>::new());
    assert_eq!(
        failed_with(&third.state, "refund").0,
        ErrorType("shop.busy".to_owned())
    );
    assert!(third.state.jobs.is_empty());
    let tried_again = |settlement: Settlement| {
        let made = step(&graph, Some(&state), &settled(1, settlement)).unwrap();
        runs(&made)
            .iter()
            .map(|run| run.attempt.get())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        tried_again(failure("shop.busy", &Value::Null, Again::MayNot)),
        Vec::<u32>::new()
    );
    assert_eq!(tried_again(Settlement::Result(json!([]))), vec![2]);
    assert_eq!(
        tried_again(failure("shop.lost", &Value::Null, Again::May)),
        vec![2]
    );
    assert_eq!(
        tried_again(failure("shop.lost", &Value::Null, Again::MayNot)),
        Vec::<u32>::new()
    );
}

/// A retry's wait is made a duration in one place: rounded to the nearest nanosecond, and the latest instant where it is longer than any (machine §5.3).
///
/// Scenario: `refund` says `first_seconds` 1.0000000005 and, apart, `first_seconds` 1e300; attempt 1 fails with a `shop.busy` that may be tried again.
///
/// Expected behavior:
/// - the first asks attempt 2 not before 1.000000001 s after the step's instant;
/// - the second not before the last instant that can be written.
#[test]
fn a_retry_s_wait_is_rounded_to_the_nearest_nanosecond_and_saturates() {
    let cases: [(f64, Instant); 2] = [
        (1.000_000_000_5, now().later_by(Duration::new(1, 1))),
        (1e300, "9999-12-31T23:59:59.999999999Z".parse().unwrap()),
    ];
    for (first_seconds, not_before) in cases {
        let graph = refunds(&json!({"retry": {"first_seconds": first_seconds}}));
        let state = begun(&graph);
        let made = step(
            &graph,
            Some(&state),
            &settled(1, failure("shop.busy", &Value::Null, Again::May)),
        )
        .unwrap();
        assert_eq!(
            runs(&made)
                .iter()
                .map(|run| run.not_before)
                .collect::<Vec<_>>(),
            vec![not_before]
        );
    }
}

/// A settlement that names no newest attempt of an open job changes nothing and records no taken id: one of an attempt after which another was asked for, one of an attempt that the run never asked for, and one that arrives after its job closed (machine §5.3, §5.9, law L4).
///
/// Scenario: attempt 1 fails and attempt 2 is asked for; then attempt 1 settles again, attempt 7 settles, and, after attempt 2 settles with a result that passes, attempt 2 settles again.
///
/// Expected behavior:
/// - each of the three gives the state that it was given, and asks for nothing.
#[test]
fn a_settlement_that_names_no_newest_attempt_changes_nothing() {
    let graph = refunds(&json!({}));
    let state = begun(&graph);
    let busy = failure("shop.busy", &Value::Null, Again::May);
    let retried = step(&graph, Some(&state), &settled(1, busy.clone()))
        .unwrap()
        .state;
    let done = step(
        &graph,
        Some(&retried),
        &settled(2, Settlement::Result(json!({"refund_id": "r1"}))),
    )
    .unwrap()
    .state;
    let unchanged = |state: &State, occurrence: Occurrence| {
        let made: Step = step(&graph, Some(state), &occurrence).unwrap();
        assert_eq!(&made.state, state);
        assert_eq!(made.commands, Vec::new());
    };
    unchanged(&retried, settled(1, busy));
    unchanged(
        &retried,
        settled(7, Settlement::Result(json!({"refund_id": "r1"}))),
    );
    unchanged(
        &done,
        settled(2, Settlement::Result(json!({"refund_id": "r1"}))),
    );
}
